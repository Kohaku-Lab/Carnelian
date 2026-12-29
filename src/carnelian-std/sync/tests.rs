//! Tests for safe synchronization primitives.

use super::{atomics, channel};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn atomics_survive_contention() {
    let value = atomics::int_new(0);
    let shared = Arc::new(value);
    let workers = (0..4)
        .map(|_| {
            let handle = Arc::clone(&shared);
            thread::spawn(move || {
                for _ in 0..100 {
                    atomics::int_fetch_add(*handle, 1);
                }
            })
        })
        .collect::<Vec<_>>();

    for worker in workers {
        worker.join().unwrap();
    }

    assert_eq!(atomics::int_load(value), 400);
}

#[test]
fn forged_handles_are_safe() {
    assert!(!atomics::bool_load(0));
    assert_eq!(atomics::int_load(99_999), 0);
    assert_eq!(atomics::int_clone(99_999), 0);
    assert_eq!(channel::clone_handle(99_999), 0);
    assert!(channel::send(99_999, 1).is_err());
    assert!(channel::try_recv(99_999).is_err());
    assert!(channel::recv_timeout(99_999, 0).is_err());
    channel::close(99_999);
}

#[test]
fn bounded_channel_supports_multiple_producers_and_consumers() {
    let handle = channel::bounded(4);

    let producers = (0..4)
        .map(|base| {
            thread::spawn(move || {
                for value in base * 25..(base + 1) * 25 {
                    channel::send(handle, value).unwrap();
                }
            })
        })
        .collect::<Vec<_>>();

    let consumers = (0..2)
        .map(|_| {
            let receiver = channel::clone_handle(handle);
            thread::spawn(move || {
                (0..50).filter_map(|_| channel::recv(receiver)).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();

    for producer in producers {
        producer.join().unwrap();
    }

    let mut values =
        consumers.into_iter().flat_map(|consumer| consumer.join().unwrap()).collect::<Vec<_>>();
    values.sort_unstable();
    assert_eq!(values, (0..100).collect::<Vec<_>>());
}

#[test]
fn unbounded_channel_supports_multiple_producers_and_consumers() {
    let handle = channel::unbounded();
    let producers = (0..2)
        .map(|base| {
            let sender = channel::clone_handle(handle);

            thread::spawn(move || {
                for value in base * 25..(base + 1) * 25 {
                    channel::send(sender, value).unwrap();
                }
            })
        })
        .collect::<Vec<_>>();

    let consumers = (0..2)
        .map(|_| {
            let receiver = channel::clone_handle(handle);

            thread::spawn(move || {
                (0..25).filter_map(|_| channel::recv(receiver)).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();

    for producer in producers {
        producer.join().unwrap();
    }

    let mut values =
        consumers.into_iter().flat_map(|consumer| consumer.join().unwrap()).collect::<Vec<_>>();
    values.sort_unstable();
    assert_eq!(values, (0..50).collect::<Vec<_>>());
}

#[test]
fn close_wakes_blocked_sender_and_receiver() {
    let sender_handle = channel::bounded(1);
    channel::send(sender_handle, 1).unwrap();
    let blocked_sender = thread::spawn(move || channel::send(sender_handle, 2).is_err());

    let receiver_handle = channel::unbounded();
    let blocked_receiver = thread::spawn(move || channel::recv(receiver_handle).is_none());

    thread::sleep(Duration::from_millis(10));
    channel::close(sender_handle);
    channel::close(receiver_handle);
    assert!(blocked_sender.join().unwrap());
    assert!(blocked_receiver.join().unwrap());
}

#[test]
fn timeout_uses_a_deadline_while_another_receiver_waits() {
    let handle = channel::unbounded();
    let clone = channel::clone_handle(handle);
    let waiting = thread::spawn(move || channel::recv_timeout(clone, 2_000));
    thread::sleep(Duration::from_millis(10));

    let started = Instant::now();
    assert_eq!(channel::recv_timeout(handle, 20), Ok(None));
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_millis(15) && elapsed < Duration::from_millis(500));

    channel::send(handle, 99).unwrap();
    assert_eq!(waiting.join().unwrap(), Ok(Some(99)));
}

#[test]
fn large_timeout_does_not_overflow_instant() {
    let handle = channel::unbounded();
    let clone = channel::clone_handle(handle);
    let waiting = thread::spawn(move || channel::recv_timeout(clone, u64::MAX));
    thread::sleep(Duration::from_millis(10));

    channel::send(handle, 42).unwrap();
    assert_eq!(waiting.join().unwrap(), Ok(Some(42)));
}

#[test]
fn closed_channels_drain_before_reporting_error() {
    let handle = channel::bounded(2);
    channel::send(handle, 4).unwrap();
    channel::send(handle, 5).unwrap();
    channel::close(handle);
    assert_eq!(channel::try_recv(handle), Ok(Some(4)));
    assert_eq!(channel::recv(handle), Some(5));
    assert!(channel::try_recv(handle).is_err());
}
