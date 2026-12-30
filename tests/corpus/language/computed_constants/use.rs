/// A folded value also works in a Rust constant expression.
fn main() {
    const WIDTH: i64 = made::TWICE;
    assert_eq!(WIDTH, 2 * made::LIMIT);
    made::main();
}
