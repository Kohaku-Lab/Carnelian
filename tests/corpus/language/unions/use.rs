/// Passes ordinary Rust values to the generated functions.
fn main() {
    let user = made::User::new(String::from("tea").into());
    assert_eq!(made::next_id(&made::key(&user.into())), made::Id::Str("TEA".to_owned()));
    assert_eq!(made::next_id(&3.into()), made::Id::Int(4));
    let order = made::Order::new(5);
    println!("{:?}", made::key(&order.into()));
}
