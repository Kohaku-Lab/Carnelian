/// Checks that counted comprehensions and constant/static receivers stop with exact messages.
fn main() {
    let stop = |run: fn() -> i64| -> String {
        let err = std::panic::catch_unwind(run).expect_err("expected a stop");
        err.downcast_ref::<String>()
            .cloned()
            .or_else(|| err.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap()
    };

    assert_eq!(made::count_quiet(&[-1, 2, 0, 5]), 2);
    assert_eq!(made::count_div(&[2, 5]), 2);
    println!("{}", stop(|| made::count_div(&[1, 0])));
    println!("{}", stop(|| made::count_index(&["x".to_owned()], 2)));
    println!(
        "{}",
        stop(|| {
            let prices = carnelian_std::Dict::from([("tea".to_owned(), 2)]);
            made::count_key(&prices, &["tea".to_owned(), "milk".to_owned()])
        })
    );
    println!("{}", stop(|| made::count_overflow(&[i64::MAX])));
    println!("{}", stop(|| made::read_const(&[made::Boxed::new(1)], 1)));
    println!("{}", stop(|| made::call_static(&[made::Boxed::new(1)], 1)));
}
