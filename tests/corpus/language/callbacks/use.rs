/// Checks that callbacks can be kept and sent by Rust.
fn main() {
    made::main();
    let f = made::adder(4);
    assert_eq!(std::thread::spawn(move || f(9)).join().unwrap(), 13);
    let cb = made::Handler::new(std::sync::Arc::new(|s| s.len() as i64));
    assert_eq!((cb.run)("ok"), 2);
    let text = String::from("a");
    let g = made::capture(&text);
    drop(text);
    assert_eq!(g("b"), "ab");
    assert_eq!(g("c"), "ac");
}
