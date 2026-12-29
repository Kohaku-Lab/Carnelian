/// The results from different turns can be kept and called independently.
fn main() {
    made::main();
    let callbacks = made::late();
    assert_eq!([callbacks[2](10), callbacks[0](10), callbacks[1](10)], [12, 10, 11]);
}
