fn main() {
    made::main();
    let mut numbers = Vec::with_capacity(64);
    numbers.push(1);
    let before = numbers.as_ptr();
    let mut groups = carnelian_std::Dict::from([("k".to_owned(), numbers)]);
    made::add(&mut groups, "k", 2);
    let after = groups.get("k").unwrap();
    assert_eq!(after, &[1, 2]);
    assert_eq!(before, after.as_ptr());
}
