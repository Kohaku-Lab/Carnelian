/// Passes ordinary Rust values to the generated functions.
fn main() {
    let user = made::UserRef::new(String::from("tea").into());
    let user = user.into();
    assert!(made::same(&user));
    assert_eq!(made::next_id(&made::key(&user)), made::Id::Str("TEA".to_owned()));
    assert_eq!(made::next_id(&3.into()), made::Id::Int(4));
    let order = made::OrderRef::new(5).into();
    assert!(made::same(&order));
    println!("{:?}", made::key(&order));
}
