fn main() {
    made::ROAD.with(|road| {
        assert_eq!(road.borrow().start.borrow().x, 3);
        assert_eq!(road.borrow().end.borrow().y, 20);
    });
    made::main();
}
