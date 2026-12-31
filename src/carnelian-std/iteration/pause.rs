//! One item in flight between the producer and the caller.

use std::cell::Cell;
use std::future::{poll_fn, Future};
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// The item that made the producer pause and the way to resume.
struct Pause<T> {
    item: Cell<Option<T>>,
    closing: Cell<bool>,
}

/// The end of an iterator at which a function gives its items.
pub struct Output<T>(Rc<Pause<T>>);

impl<T> Output<T> {
    /// Whether a prepared source must be released without taking an item.
    pub fn closing(&self) -> bool {
        self.0.closing.get()
    }

    /// Gives one item. On the next poll `false` means leave through the cleanup path.
    pub async fn give(&self, item: T) -> bool {
        assert!(!self.0.closing.get(), "cannot yield while closing");
        self.0.item.set(Some(item));
        let mut waiting = true;
        poll_fn(|_| {
            if std::mem::take(&mut waiting) {
                Poll::Pending
            } else {
                Poll::Ready(!self.0.closing.get())
            }
        })
        .await
    }
}

/// A synchronous step of the state machine Rust generates for the producing function.
pub(super) fn machine<T, E, F>(
    start: impl FnOnce(Output<T>) -> F,
    mut started: bool,
) -> impl FnMut(bool) -> Result<Option<T>, E>
where
    F: Future<Output = Result<(), E>>,
{
    let pause = Rc::new(Pause { item: Cell::new(None), closing: Cell::new(false) });
    let mut body = Box::pin(start(Output(pause.clone())));

    move |close| {
        if close && !started {
            return Ok(None);
        }
        started = true;
        pause.closing.set(close);

        let mut context = Context::from_waker(Waker::noop());
        match body.as_mut().poll(&mut context) {
            Poll::Ready(result) => result.map(|()| None),
            Poll::Pending if close => panic!("cannot yield while closing"),
            Poll::Pending => {
                Ok(Some(pause.item.take().expect("an iterator can only pause at yield")))
            }
        }
    }
}
