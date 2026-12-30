fn main() {
    made::main();
    let mut numbers = Vec::with_capacity(64);
    numbers.push(1);
    let before = numbers.as_ptr();
    let mut groups = carnelian_std::Dict::from([("k".to_owned(), carnelian_std::shared::plain::shared(numbers))]);
    made::add(&mut groups, "k", 2);
    let after = groups.get("k").unwrap().borrow();
    assert_eq!(*after, [1, 2]);
    assert_eq!(before, after.as_ptr());
}
