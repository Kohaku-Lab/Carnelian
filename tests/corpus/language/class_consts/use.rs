use made::{BaseRef as Base, ChildRef as Child, GrandchildRef as Grandchild};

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
        Child::TAGS().borrow()
    );
    let child = Child::default();
    println!("{} {:?}", child.borrow().n, child.more(Child::A));
    let grandchild = Grandchild::default();
    println!(
        "{} {:?} {} {} {:?}",
        grandchild.borrow().child.n,
        grandchild.more(Child::A),
        Grandchild::B,
        Grandchild::DOUBLE,
        Grandchild::TAGS().borrow()
    );
}
