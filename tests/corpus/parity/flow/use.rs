fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split(';').collect();
        let ints: Vec<i64> =
            words[0].split(',').filter(|one| !one.is_empty()).map(|one| one.parse().unwrap()).collect();
        println!("{}", made::answer(
            &ints,
            words[1],
            words[2].parse().unwrap(),
            words[3].parse().unwrap(),
            words[4].parse().unwrap(),
        ));
    }
}
