mod inventory;

use carnelian_std::own::At;
use inventory::{reduce_prices, restock, InventoryRef, Item};

fn main() {
    let tags = |all: &[&str]| all.iter().map(|tag| tag.to_string()).collect::<Vec<_>>();
    let shop = InventoryRef::new(vec![]);
    shop.add(Item::new("tea".to_owned(), 4.5, 12, tags(&["drink"])));
    shop.add(Item::new("coffee".to_owned(), 8.0, 3, tags(&["drink", "new"])));
    shop.add(Item::new("cup".to_owned(), 6.25, 7, tags(&[])));
    println!("{}\n", shop.report());

    println!("sold 4 cups: {}", shop.sell("cup", 4));
    println!("sold 9 coffees: {}", shop.sell("coffee", 9));
    println!("has milk: {}", shop.has("milk"));
    println!("low: {}\n", shop.low(5).join(", "));

    restock(&mut shop.borrow_mut(), 5, 20);
    reduce_prices(&mut shop.borrow_mut().items, "drink", 0.5);
    println!("{}", shop.report());
}
