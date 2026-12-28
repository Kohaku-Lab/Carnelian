fn main() {
    let team = made::team();
    println!("{team:?}");
    println!("{:?}", made::ages(&team));
    println!("{:?}", made::by_name(&[team.clone()], false)[0].name);
    println!("{:?}", made::by_name(&[team.clone()], true)[0].name);
    println!("{:?}", made::names(&team));

    println!("{:?}", made::pairs(&[1, 2]));
    println!("{:?}", made::flat(&[vec![3, 1], vec![1, 3], vec![5]]));
    println!("{:?}", made::again(&[1, 2, 3]));
    println!("{} {:?}", made::mean(1.5, 2), made::same(&[1]));

    std::panic::set_hook(Box::new(|why| println!("{}", why.payload().downcast_ref::<String>().unwrap())));
    for at in [0, 2, -3, 3, -4, i64::MIN] {
        println!("{at}: {:?}", std::panic::catch_unwind(|| made::item(&[7, 8, 9], at)).ok());
    }
}
