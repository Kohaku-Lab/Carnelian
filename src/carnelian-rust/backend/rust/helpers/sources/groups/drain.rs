//! Ordered failures from the rows cancelled by a parallel comprehension.

/// The result, the cleanup failures in input order and the index of the first failed row.
pub async fn drain_rows<A, T, E>(
    rows: Vec<A>,
    call: impl AsyncFn(A, &dyn Fn() -> bool, &std::cell::RefCell<Option<Box<dyn std::error::Error>>>) -> Option<Result<T, E>>,
    parent: &dyn Fn() -> bool,
) -> (Option<Result<Vec<T>, E>>, Vec<(usize, Box<dyn std::error::Error>)>, usize) {
    let failed = std::cell::Cell::new(usize::MAX);
    let closed = std::cell::RefCell::new(Vec::new());
    let rows = rows.into_iter().enumerate().collect();

    let result = waiting(rows, async |(at, row), signal| {
        let cleanup = std::cell::RefCell::new(None);
        let value = call(row, signal, &cleanup).await;
        if let Some(error) = cleanup.into_inner() {
            closed.borrow_mut().push((at, error));
        }
        if matches!(value, Some(Err(_))) { failed.set(at.min(failed.get())); }
        value
    }, parent).await;

    let mut closed = closed.into_inner();
    closed.sort_by_key(|(at, _)| *at);
    (result, closed, failed.get())
}
