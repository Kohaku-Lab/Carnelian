fn main() {
    let road: &made::Line = &made::ROAD;
    assert_eq!(road.start.x, 3);
    assert_eq!(road.end.y, 20);
    made::main();
}
