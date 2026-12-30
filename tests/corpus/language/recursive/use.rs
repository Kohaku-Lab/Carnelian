use carnelian_std::Apart;

fn main() {
    made::main();

    let first = made::NodeRef::new(1, None);
    first.borrow_mut().next = Some(first.clone());
    let copy = first.apart();
    assert!(first == copy);
    copy.borrow_mut().value = 9;
    assert_eq!(copy.borrow().next.as_ref().unwrap().borrow().value, 9);
    assert_eq!(first.borrow().value, 1);
    first.borrow_mut().next = None;
    copy.borrow_mut().next = None;
}
