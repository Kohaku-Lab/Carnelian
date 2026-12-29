//! Safe bounded and unbounded integer channels with opaque registry handles.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The mutable queue and closure state protected by a channel mutex.
struct ChannelState {
    queue: VecDeque<i64>,
    capacity: Option<usize>,
    closed: bool,
}

/// The synchronization objects shared by all channel handles.
struct IntChannel {
    state: Mutex<ChannelState>,
    can_send: Condvar,
    can_receive: Condvar,
}

/// A channel operation could not use its opaque handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelFailure {
    /// The channel is closed, drained or unknown.
    Closed,
}

static CHANNELS: OnceLock<Mutex<HashMap<i64, Arc<IntChannel>>>> = OnceLock::new();
static NEXT_CHANNEL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);

/// Returns the process-wide channel registry.
fn channels() -> &'static Mutex<HashMap<i64, Arc<IntChannel>>> {
    CHANNELS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Allocates the next positive channel handle.
fn next_channel() -> i64 {
    loop {
        let current = NEXT_CHANNEL.load(std::sync::atomic::Ordering::Relaxed);

        let following = current.checked_add(1).unwrap_or(1);

        if NEXT_CHANNEL
            .compare_exchange(
                current,
                following,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::Relaxed,
            )
            .is_ok()
        {
            return current;
        }
    }
}

/// Looks up a channel without exposing the registry lock.
fn lookup(handle: i64) -> Option<Arc<IntChannel>> {
    channels().lock().unwrap_or_else(|error| error.into_inner()).get(&handle).cloned()
}

/// Removes closed channels after their queue has been drained.
fn remove_if_drained(handle: i64, channel: &Arc<IntChannel>, state: &ChannelState) {
    if !state.closed || !state.queue.is_empty() {
        return;
    }

    let mut all = channels().lock().unwrap_or_else(|error| error.into_inner());
    if all.get(&handle).is_some_and(|found| Arc::ptr_eq(found, channel)) {
        all.remove(&handle);
    }
}

/// Creates and registers a channel with the requested capacity.
fn make_channel(capacity: Option<usize>) -> i64 {
    let handle = next_channel();
    let channel = Arc::new(IntChannel {
        state: Mutex::new(ChannelState { queue: VecDeque::new(), capacity, closed: false }),
        can_send: Condvar::new(),
        can_receive: Condvar::new(),
    });
    channels().lock().unwrap_or_else(|error| error.into_inner()).insert(handle, channel);
    handle
}

/// Makes an unbounded integer channel and returns its shared handle.
pub fn unbounded() -> i64 {
    make_channel(None)
}

/// Makes a bounded integer channel and returns its shared handle.
pub fn bounded(capacity: usize) -> i64 {
    assert!(capacity > 0, "channel capacity must be at least 1");
    make_channel(Some(capacity))
}

/// Clones a channel handle, giving zero for an unknown handle.
pub fn clone_handle(handle: i64) -> i64 {
    lookup(handle).map_or(0, |_| handle)
}

/// Sends an integer, waiting for room until the channel closes.
pub fn send(handle: i64, value: i64) -> Result<(), ChannelFailure> {
    let Some(channel) = lookup(handle) else { return Err(ChannelFailure::Closed) };
    let mut state = channel.state.lock().unwrap_or_else(|error| error.into_inner());

    while !state.closed && state.capacity.is_some_and(|capacity| state.queue.len() >= capacity) {
        state = channel.can_send.wait(state).unwrap_or_else(|error| error.into_inner());
    }

    if state.closed {
        return Err(ChannelFailure::Closed);
    }

    state.queue.push_back(value);
    channel.can_receive.notify_one();
    Ok(())
}

/// Attempts to send an integer, distinguishing a full channel from a closed one.
pub fn try_send(handle: i64, value: i64) -> Result<bool, ChannelFailure> {
    let Some(channel) = lookup(handle) else { return Err(ChannelFailure::Closed) };
    let mut state = channel.state.lock().unwrap_or_else(|error| error.into_inner());

    if state.closed {
        return Err(ChannelFailure::Closed);
    }
    if state.capacity.is_some_and(|capacity| state.queue.len() >= capacity) {
        return Ok(false);
    }

    state.queue.push_back(value);
    channel.can_receive.notify_one();
    Ok(true)
}

/// Closes a channel for every handle and wakes all blocked operations.
pub fn close(handle: i64) {
    let Some(channel) = lookup(handle) else { return };
    let state = &mut channel.state.lock().unwrap_or_else(|error| error.into_inner());
    state.closed = true;
    channel.can_send.notify_all();
    channel.can_receive.notify_all();
    remove_if_drained(handle, &channel, state);
}

/// Receives the next integer, or `None` after a closed channel is drained.
pub fn recv(handle: i64) -> Option<i64> {
    let channel = lookup(handle)?;
    let mut state = channel.state.lock().unwrap_or_else(|error| error.into_inner());

    while state.queue.is_empty() && !state.closed {
        state = channel.can_receive.wait(state).unwrap_or_else(|error| error.into_inner());
    }

    let value = state.queue.pop_front();
    if value.is_some() {
        channel.can_send.notify_one();
    }
    remove_if_drained(handle, &channel, &state);
    value
}

/// Tries to receive, distinguishing an open empty channel from a closed one.
pub fn try_recv(handle: i64) -> Result<Option<i64>, ChannelFailure> {
    let Some(channel) = lookup(handle) else { return Err(ChannelFailure::Closed) };
    let mut state = channel.state.lock().unwrap_or_else(|error| error.into_inner());

    if state.queue.is_empty() && state.closed {
        remove_if_drained(handle, &channel, &state);
        return Err(ChannelFailure::Closed);
    }

    let value = state.queue.pop_front();
    if value.is_some() {
        channel.can_send.notify_one();
    }
    remove_if_drained(handle, &channel, &state);
    Ok(value)
}

/// Receives with a monotonic deadline, distinguishing timeout from closure.
pub fn recv_timeout(handle: i64, milliseconds: u64) -> Result<Option<i64>, ChannelFailure> {
    let Some(channel) = lookup(handle) else { return Err(ChannelFailure::Closed) };

    let deadline = Instant::now().checked_add(Duration::from_millis(milliseconds));
    let mut state = channel.state.lock().unwrap_or_else(|error| error.into_inner());

    while state.queue.is_empty() && !state.closed {
        let Some(limit) = deadline else {
            state = channel.can_receive.wait(state).unwrap_or_else(|error| error.into_inner());
            continue;
        };

        let Some(remaining) = limit.checked_duration_since(Instant::now()) else {
            return Ok(None);
        };

        let (next, waited) = channel
            .can_receive
            .wait_timeout(state, remaining)
            .unwrap_or_else(|error| error.into_inner());
        state = next;
        if waited.timed_out() && state.queue.is_empty() && !state.closed {
            return Ok(None);
        }
    }

    if state.queue.is_empty() && state.closed {
        remove_if_drained(handle, &channel, &state);
        return Err(ChannelFailure::Closed);
    }

    let value = state.queue.pop_front();
    if value.is_some() {
        channel.can_send.notify_one();
    }
    remove_if_drained(handle, &channel, &state);
    Ok(value)
}
