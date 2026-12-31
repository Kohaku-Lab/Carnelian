//! Cooperative cancellation of a wait outside the program.

/// Drops only the pending foreign operation when a sibling requests cancellation.
pub async fn leaf<F: std::future::Future>(task: F, cancel: &dyn Fn() -> bool) -> Option<F::Output> {
    let mut task = std::pin::pin!(task);
    std::future::poll_fn(|cx| {
        if cancel() {
            std::task::Poll::Ready(None)
        } else {
            task.as_mut().poll(cx).map(Some)
        }
    }).await
}
