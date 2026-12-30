/// Checks that Rust can keep a callback and supply its own.
fn main() {
    made::main();
    let f = made::adder(4);
    assert_eq!(f(9), 13);
    let cb = made::Handler::new(std::rc::Rc::new(|s| s.len() as i64));
    assert_eq!((cb.run)("ok"), 2);
    let text = String::from("a");
    let g = made::capture(&text);
    drop(text);
    assert_eq!(g("b"), "ab");
    assert_eq!(g("c"), "ac");
}
