//! Safe synchronization primitives exposed to Carnelian's standard library.

mod atomics;
mod channel;
#[cfg(test)]
mod tests;

pub use atomics::{
    bool_clone, bool_compare_exchange, bool_load, bool_new, bool_store, bool_swap, int_clone,
    int_compare_exchange, int_fetch_add, int_fetch_sub, int_load, int_new, int_store, int_swap,
};
pub use channel::{
    bounded, clone_handle, close, recv, recv_timeout, send, try_recv, try_send, unbounded,
    ChannelFailure,
};
