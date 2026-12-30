use made::{count, first_above, report, restock, ItemRef};

fn main() {
    let mut items = vec![ItemRef::new("tea".to_owned(), 1), ItemRef::new("rice".to_owned(), 9)];
    restock(&mut items, 5);
    println!("{}", report(&items));

    let words: Vec<String> = ["b", "a", "b"].map(String::from).to_vec();
    println!("{:?}", count(&words));
    println!("{} {}", first_above(&[1, 5, 9], 4), first_above(&[], 4));
}
