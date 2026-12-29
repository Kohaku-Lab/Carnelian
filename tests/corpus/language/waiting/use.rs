use std::future::Future;

/// Inspects a mutable argument as soon as the function completes.
fn main() {
    let mut rows = Vec::new();
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let answer = Box::pin(made::total(&mut rows)).as_mut().poll(&mut cx);
    assert_eq!(answer, std::task::Poll::Ready(21));
    println!("{rows:?}");
}
