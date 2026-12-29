//! Safe registry-backed atomic values for the synchronization standard library.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// The registry of boolean atomic values.
type BoolMap = HashMap<i64, Arc<AtomicBool>>;
/// The registry of signed integer atomic values.
type IntMap = HashMap<i64, Arc<AtomicI64>>;

static BOOLS: OnceLock<Mutex<BoolMap>> = OnceLock::new();
static INTS: OnceLock<Mutex<IntMap>> = OnceLock::new();
static NEXT_BOOL: AtomicI64 = AtomicI64::new(1);
static NEXT_INT: AtomicI64 = AtomicI64::new(1);

/// Returns the process-wide boolean registry.
fn bools() -> &'static Mutex<BoolMap> {
    BOOLS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns the process-wide signed integer registry.
fn ints() -> &'static Mutex<IntMap> {
    INTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Allocates the next positive opaque handle.
fn next(counter: &AtomicI64) -> i64 {
    loop {
        let current = counter.load(Ordering::Relaxed);
        let following = current.checked_add(1).unwrap_or(1);
        if counter.compare_exchange(current, following, Ordering::SeqCst, Ordering::Relaxed).is_ok()
        {
            return current;
        }
    }
}

/// Looks up a boolean value without exposing the registry lock.
fn bool_value(handle: i64) -> Option<Arc<AtomicBool>> {
    bools().lock().unwrap_or_else(|error| error.into_inner()).get(&handle).cloned()
}

/// Looks up a signed integer without exposing the registry lock.
fn int_value(handle: i64) -> Option<Arc<AtomicI64>> {
    ints().lock().unwrap_or_else(|error| error.into_inner()).get(&handle).cloned()
}

/// Makes an atomic boolean and returns its opaque handle.
pub fn bool_new(value: bool) -> i64 {
    let handle = next(&NEXT_BOOL);
    bools()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(handle, Arc::new(AtomicBool::new(value)));
    handle
}

/// Reads an atomic boolean, giving `false` for an unknown handle.
pub fn bool_load(handle: i64) -> bool {
    bool_value(handle).is_some_and(|value| value.load(Ordering::SeqCst))
}

/// Stores an atomic boolean, ignoring an unknown handle safely.
pub fn bool_store(handle: i64, value: bool) {
    if let Some(atomic) = bool_value(handle) {
        atomic.store(value, Ordering::SeqCst);
    }
}

/// Swaps an atomic boolean, giving `false` for an unknown handle.
pub fn bool_swap(handle: i64, value: bool) -> bool {
    bool_value(handle).is_some_and(|atomic| atomic.swap(value, Ordering::SeqCst))
}

/// Compares and exchanges an atomic boolean, giving `false` for an unknown handle.
pub fn bool_compare_exchange(handle: i64, current: bool, new: bool) -> bool {
    bool_value(handle).is_some_and(|atomic| {
        atomic.compare_exchange(current, new, Ordering::SeqCst, Ordering::SeqCst).is_ok()
    })
}

/// Clones an atomic boolean handle, giving zero for an unknown handle.
pub fn bool_clone(handle: i64) -> i64 {
    bool_value(handle).map_or(0, |_| handle)
}

/// Makes an atomic signed integer and returns its opaque handle.
pub fn int_new(value: i64) -> i64 {
    let handle = next(&NEXT_INT);
    ints()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(handle, Arc::new(AtomicI64::new(value)));
    handle
}

/// Reads an atomic signed integer, giving zero for an unknown handle.
pub fn int_load(handle: i64) -> i64 {
    int_value(handle).map_or(0, |value| value.load(Ordering::SeqCst))
}

/// Stores an atomic signed integer, ignoring an unknown handle safely.
pub fn int_store(handle: i64, value: i64) {
    if let Some(atomic) = int_value(handle) {
        atomic.store(value, Ordering::SeqCst);
    }
}

/// Adds to an atomic signed integer and gives its previous value.
pub fn int_fetch_add(handle: i64, delta: i64) -> i64 {
    int_value(handle).map_or(0, |atomic| atomic.fetch_add(delta, Ordering::SeqCst))
}

/// Subtracts from an atomic signed integer and gives its previous value.
pub fn int_fetch_sub(handle: i64, delta: i64) -> i64 {
    int_value(handle).map_or(0, |atomic| atomic.fetch_sub(delta, Ordering::SeqCst))
}

/// Swaps an atomic signed integer, giving zero for an unknown handle.
pub fn int_swap(handle: i64, value: i64) -> i64 {
    int_value(handle).map_or(0, |atomic| atomic.swap(value, Ordering::SeqCst))
}

/// Compares and exchanges an atomic signed integer, giving `false` for an unknown handle.
pub fn int_compare_exchange(handle: i64, current: i64, new: i64) -> bool {
    int_value(handle).is_some_and(|atomic| {
        atomic.compare_exchange(current, new, Ordering::SeqCst, Ordering::SeqCst).is_ok()
    })
}

/// Clones an atomic signed integer handle, giving zero for an unknown handle.
pub fn int_clone(handle: i64) -> i64 {
    int_value(handle).map_or(0, |_| handle)
}
