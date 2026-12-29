//! The runtime for an async entry point.

/// Runs the program to completion on the current thread.
pub fn block_on<F: std::future::Future>(program: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("cannot start Tokio");
    runtime.block_on(program)
}
