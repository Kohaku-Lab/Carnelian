/// Runs reductions and checks full-width comparisons with numbers supplied by Rust.
fn main() {
    made::main();
    let high = u64::MAX;
    assert!(made::wide(high - 1, high, high, &[high]));
    assert!(!made::wide(high - 1, high, high, &[0]));
    assert!(!made::wide(high, 0, high, &[0]));
    assert_eq!(made::joined(&[], ","), "");
    assert_eq!(made::best(&["two".into(), "one".into()]), "two");
    assert!(std::panic::catch_unwind(|| made::best(&[])).is_err());
    let mut words = vec!["NaN".into(), "1".into()];
    assert!(std::panic::catch_unwind(|| made::least(&words)).is_err());
    words.push("oops".into());
    assert!(made::least(&words).is_err());
}
