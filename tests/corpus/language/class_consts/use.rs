use made::{Base, Child};

fn main() {
    let base = Base::new();
    println!(
        "{:?} {} {} {} {} {} {:?}",
        base,
        Base::A,
        Base::B,
        Child::A,
        Child::B,
        Child::DOUBLE,
        Child::tags()
    );
    let child = Child::default();
    println!("{} {:?}", child.n, child.more(Child::A));
}
