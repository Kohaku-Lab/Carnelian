use carnelian_std::own::At as _;

fn main() {
    let team = made::team();
    println!("{team:?}");
    println!("{:?}", made::ages(&team));
    println!("{:?}", made::by_name(&[team.clone()], false)[0].borrow().name);
    println!("{:?}", made::by_name(&[team.clone()], true)[0].borrow().name);
    println!("{:?}", made::names(&team));
    let sorted = made::by_name(std::slice::from_ref(&team), false);
    sorted[0].borrow_mut().age = 7;
    assert_eq!(made::ages(&team), [2, 7]);

    println!("{:?}", made::pairs(&[1, 2]));
    println!("{:?}", made::flat(&[vec![3, 1], vec![1, 3], vec![5]]));
    println!("{:?}", made::again(&[1, 2, 3]));
    println!("{} {:?}", made::mean(1.5, 2), made::same(vec![1]));

    std::panic::set_hook(Box::new(|why| println!("{}", why.payload_as_str().unwrap())));
    for at in [0, 2, -3, 3, -4, i64::MIN] {
        println!("{at}: {:?}", std::panic::catch_unwind(|| made::item(&[7, 8, 9], at)).ok());
    }
}
