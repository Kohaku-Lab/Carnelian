/// The same decorated function is callable from Rust.
fn main() {
    made::main();
    assert_eq!(made::advance(20), 22);
}
