//! The error family, concrete cause and lifetime of a chain that leaves a worker.

use std::error::Error;
use std::rc::Rc;
use std::thread;

use super::{TypeError, ValueError};

/// A small stack suffices for sending, receiving, inspecting and releasing a deep chain.
#[test]
fn deep_worker_chain() {
    /// The number of pairs of family errors above the I/O cause.
    const DEPTH: usize = 25_000;
    let worker = thread::Builder::new().stack_size(256 * 1024);
    let sent = worker.spawn(|| chain(DEPTH).__post()).unwrap().join().unwrap();

    let receiver = thread::Builder::new().stack_size(256 * 1024);
    let done = receiver.spawn(move || {
        let error = sent();
        let outer = ValueError::new("outer".into()).because(Rc::new(error.clone()));
        drop(outer);
        inspect(&error, DEPTH);
        drop(error);
        drop(chain(DEPTH).__post());
    });
    done.unwrap().join().unwrap();
}

/// Two different family handles per layer above a typed I/O failure.
fn chain(depth: usize) -> ValueError {
    let io = std::io::Error::from_raw_os_error(2);
    let mut current = ValueError::new("start".into()).__because(Rc::new(io));
    for i in 1..=depth {
        let prior = TypeError::new(format!("step {i}")).because(Rc::new(current));
        current = ValueError::new(i.to_string()).because(Rc::new(prior));
    }
    current
}

/// Every expected type and message from the root down to the original OS code.
fn inspect(error: &ValueError, depth: usize) {
    let mut current: &(dyn Error + 'static) = error;
    for i in (1..=depth).rev() {
        assert!(current.is::<ValueError>());
        assert_eq!(current.to_string(), i.to_string());
        let cause = current.source().unwrap();
        assert!(cause.is::<TypeError>());
        assert_eq!(cause.to_string(), format!("step {i}"));
        current = cause.source().unwrap();
    }

    assert_eq!(current.to_string(), "start");
    let io = current.source().unwrap().downcast_ref::<std::io::Error>().unwrap();
    assert_eq!(io.raw_os_error(), Some(2));
}
