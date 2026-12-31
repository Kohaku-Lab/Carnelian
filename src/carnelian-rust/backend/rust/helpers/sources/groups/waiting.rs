//! Concurrent waits in input order, including cleanup of already started items.

/// Drives the admitted futures until they finish or unwind their entered scopes.
pub async fn waiting<A, T, E>(
    rows: Vec<A>,
    call: impl AsyncFn(A, &dyn Fn() -> bool) -> Option<Result<T, E>>,
    parent: &dyn Fn() -> bool,
) -> Option<Result<Vec<T>, E>> {
    let failed = std::cell::Cell::new(false);
    let cancelled = || failed.get() || parent();
    let mut results: Vec<_> = (0..rows.len()).map(|_| None).collect();
    let mut tasks = Vec::new();
    let mut rows = rows.into_iter();

    std::future::poll_fn(|cx| {
        let mut at = 0;
        let mut ready = true;
        loop {
            if at == tasks.len() {
                if cancelled() { break; }
                let Some(row) = rows.next() else { break };
                tasks.push(Some(Box::pin(call(row, &cancelled))));
            }

            if let Some(task) = &mut tasks[at] {
                match std::future::Future::poll(task.as_mut(), cx) {
                    std::task::Poll::Pending => ready = false,
                    std::task::Poll::Ready(result) => {
                        if matches!(result, Some(Err(_))) && !failed.replace(true) {
                            cx.waker().wake_by_ref();
                        }
                        results[at] = result;
                        tasks[at] = None;
                    }
                }
            }

            at += 1;
        }

        if ready { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    }).await;
    if parent() && !failed.get() { return None; }
    Some(results.into_iter().flatten().collect())
}
