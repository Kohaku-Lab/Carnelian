fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let numbers: Vec<i64> = line.split(',').map(|one| one.parse().unwrap()).collect();

        println!(
            "{:?} {:?} {:?} {:?} {:?} {}",
            made::two_names(&numbers),
            made::then_a_new_value(&numbers),
            made::then_another_source(&numbers),
            made::part_of_an_object(&numbers),
            made::hidden_by_an_item(&numbers),
            made::three_names(&numbers)
        );
    }
}
