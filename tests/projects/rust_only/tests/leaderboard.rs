use leaderboard::rank::spread;
use leaderboard::{count_by_team, Storage};

/// Three players in two teams.
fn storage() -> Storage {
    let mut storage = Storage::default();
    storage.add("ann", "red", 3.0);
    storage.add("bob", "blue", 7.5);
    storage.add("eve", "red", 5.0);
    storage
}

#[test]
fn rust_uses_a_module_and_a_module_uses_rust() {
    let storage = storage();
    assert_eq!(storage.best(2), "bob > eve");
    assert_eq!(Storage::default().best(2), "nobody");
    assert_eq!(spread(storage.players()), 4.5);
}

#[test]
fn a_dict_keeps_its_order() {
    let counts = count_by_team(storage().players());
    let counts: Vec<(String, i64)> = counts.into_iter().collect();
    assert_eq!(counts, [("red".to_owned(), 2), ("blue".to_owned(), 1)]);
}
