use made::{MemberRef, TeamRef};

fn main() {
    let member = |name: &str, age: i64| MemberRef::new(name.to_owned(), age);
    let team = TeamRef::new(vec![member("a", 3), member("b", 2), member("c", 1)]);

    println!("{:?} {:?}", made::source_changes().borrow(), made::source_is_replaced());
    println!("{}", made::passed(&team));
    println!("{:?}", made::nested(&[team.clone(), TeamRef::new(vec![])]));
    println!("{:?}", made::part_of_a_view(&team));
    println!("{:?}", made::taken_names(&[3, 1, 2], 1));
    println!("{:?}", made::used_twice("x"));
}
