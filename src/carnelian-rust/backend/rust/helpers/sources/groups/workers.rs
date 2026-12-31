//! Bounded workers for independent calls in a comprehension.

/// Assigns input rows in order, draining every started job before reporting the earliest error.
pub fn workers<A: Send, T: Send, E: Send>(
    rows: Vec<A>,
    call: impl Fn(A) -> Result<T, E> + Sync,
    location: &str,
) -> Result<Vec<T>, E> {
    let count = std::thread::available_parallelism().map_or(1, usize::from).min(rows.len());
    let mut results: Vec<_> = (0..rows.len()).map(|_| None).collect();
    let next = std::sync::Mutex::new(Some(rows.into_iter().enumerate()));
    let run = || {
        let mut done = Vec::new();
        loop {
            let row = next.lock().unwrap().as_mut().and_then(Iterator::next);
            let Some((i, input)) = row else { break };
            let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| call(input)));
            let failed = !matches!(value, Ok(Ok(_)));
            done.push((i, value));

            if failed {
                let remaining = next.lock().unwrap().take();
                drop(remaining);
                break;
            }
        }
        done
    };

    std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..count {
            let started = std::thread::Builder::new().spawn_scoped(scope, run);
            workers.push(started.unwrap_or_else(|e| {
                let remaining = next.lock().unwrap().take();
                drop(remaining);
                panic!("{location}cannot start thread for this call: {e}")
            }));
        }

        for worker in workers {
            for (index, value) in worker.join().unwrap_or_else(|stop| std::panic::resume_unwind(stop)) {
                results[index] = Some(value);
            }
        }
    });
    results.into_iter().flatten().map(|v| v.unwrap_or_else(|p| std::panic::resume_unwind(p))).collect()
}
