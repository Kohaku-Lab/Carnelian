use made::{Base, Child, Grandchild};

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
    let grandchild = Grandchild::default();
    println!(
        "{} {:?} {} {} {:?}",
        grandchild.n,
        grandchild.more(Child::A),
        Grandchild::B,
        Grandchild::DOUBLE,
        Grandchild::tags()
    );
}
