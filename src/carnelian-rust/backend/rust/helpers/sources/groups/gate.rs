//! A synchronous group starts only after every scoped worker is ready.

/// The start decision shared by all workers in one block.
#[derive(Default)]
struct Start {
    allowed: std::sync::Mutex<Option<bool>>,
    changed: std::sync::Condvar,
}

/// The caller's permission to start the prepared calls.
pub struct Gate(std::sync::Arc<Start>);

/// A started call that returns before the group finishes.
pub struct Worker<'scope, T>(std::thread::ScopedJoinHandle<'scope, Option<T>>);

impl Gate {
    /// A closed gate for one group.
    pub fn new() -> Self {
        Self(std::sync::Arc::default())
    }

    /// A worker that waits for the caller's decision before entering its body.
    pub fn start<'scope, 'env, T: Send + 'scope>(
        &self,
        scope: &'scope std::thread::Scope<'scope, 'env>,
        location: &str,
        call: impl FnOnce() -> T + Send + 'scope,
    ) -> Worker<'scope, T> {
        let gate = self.0.clone();
        let worker = std::thread::Builder::new().spawn_scoped(scope, move || {
            let state = gate.allowed.lock().unwrap();
            let open = *gate.changed.wait_while(state, |value| value.is_none()).unwrap();
            (open == Some(true)).then(call)
        });

        Worker(worker.unwrap_or_else(|error| {
            self.decide(false);
            panic!("{location}cannot start thread for this call: {error}")
        }))
    }

    /// Releases every worker once the last thread has started.
    pub fn open(self) {
        self.decide(true);
    }

    /// Notifies every parked worker of the first decision.
    fn decide(&self, open: bool) {
        let mut state = self.0.allowed.lock().unwrap();
        if state.is_none() {
            *state = Some(open);
            self.0.changed.notify_all();
        }
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        self.decide(false);
    }
}

impl<T> Worker<'_, T> {
    /// The worker's value or the original stop, without a second traceback.
    pub fn join(self) -> T {
        self.0.join().unwrap_or_else(|stop| std::panic::resume_unwind(stop)).unwrap()
    }
}
