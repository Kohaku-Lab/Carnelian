fn main() {
    println!("{} {}", made::add(2, 3), made::area(4, 5));
    made::nothing(1);
    println!("{}", made::lowest() == i64::MIN);

    std::panic::set_hook(Box::new(|why| println!("{}", why.payload().downcast_ref::<String>().unwrap())));
    let stopped = |f: fn() -> i64| std::panic::catch_unwind(f).is_err();
    println!("{}", stopped(|| made::add(i64::MAX, 1)));
    println!("{}", stopped(|| made::area(i64::MIN, 1)));
}
