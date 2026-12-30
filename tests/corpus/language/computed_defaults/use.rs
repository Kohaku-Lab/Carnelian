/// Runs the default expressions and the Rust constructor.
fn main() {
    made::main();
    assert_eq!(made::Shape::default().twice, 6);
}
