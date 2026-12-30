use made::{top_names, UserRef};

fn main() {
    let user = |name: &str, score: f64, active: bool| UserRef::new(name.to_owned(), score, active);
    let users = [
        user("ann", 1.0, true),
        user("bob", 3.5, true),
        user("cat", 9.0, false),
        user("dan", 3.5, true),
        user("eve", -0.0, true),
        user("fay", 0.0, true),
    ];

    for limit in [10, 2, 0, -1, -100, i64::MAX] {
        println!("{limit}: {:?}", top_names(&users, limit));
    }
    println!("{:?}", top_names(&[], 1));

    std::panic::set_hook(Box::new(|why| println!("{}", why.payload_as_str().unwrap())));
    let users = [user("ann", f64::NAN, true), user("bob", 1.0, true)];
    println!("{}", std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| top_names(&users, 1))).is_err());
}
