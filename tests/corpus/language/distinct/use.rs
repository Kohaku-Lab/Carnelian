fn main() {
    fn small<T: Copy + Eq>() {}
    fn comparable<T: Eq>() {}
    small::<made::Ticket>();
    assert_eq!(made::Ticket::default().number, made::EventNo(0));
    small::<made::Entry>();
    comparable::<made::Board>();
    let value: u64 = made::EventNo(u64::MAX).0;
    assert_eq!(value, u64::MAX);
    made::main();
}
