/// Calls from Rust and duplicate names that only the running program can know.
fn main() {
    use carnelian_std::Dict;
    made::main();
    let extra = Dict::from([("extra".to_owned(), 4)]);
    let items = carnelian_std::shared::plain::shared(vec![2, 3]);
    let options = carnelian_std::shared::plain::shared(extra.clone());
    assert_eq!(made::total(1, &items, 2, &options), 20);
    assert_eq!(made::dynamic(&extra), 7);
    for key in ["base", "suffix"] {
        let wrong = Dict::from([(key.to_owned(), 2)]);
        assert!(std::panic::catch_unwind(|| made::dynamic(&wrong)).is_err());
    }
}
