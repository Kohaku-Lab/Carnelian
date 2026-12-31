//! A panic returned by a joined thread.

/// The thread's result or a stop at the join, with a message for string payloads.
pub fn stop_panic<T>(result: std::thread::Result<T>, line: u32) -> T {
    let payload = match result {
        Ok(value) => return value,
        Err(payload) => payload,
    };

    let message = payload.downcast_ref::<&str>().copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
    match message {
        Some(text) => panic!("{FILE}:{line}: thread panicked: {text}"),
        None => panic!("{FILE}:{line}: thread panicked"),
    }
}
