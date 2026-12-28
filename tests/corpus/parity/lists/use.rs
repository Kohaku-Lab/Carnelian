fn main() {
    let letters = ["a", "Z", "0", "é", "名"];

    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split(' ').collect();
        let int = |at: usize| words[at].parse::<i64>().unwrap();

        let numbers: Vec<i64> = words[0].split(',').map(|one| one.parse().unwrap()).collect();
        let pairs: Vec<made::Pair> = numbers
            .iter()
            .enumerate()
            .map(|(at, key)| (at, *key, letters[key.rem_euclid(5) as usize]))
            .map(|(at, key, letter)| made::Pair::new(key, format!("{letter}{}", at % 3)))
            .collect();

        let part = made::part(&numbers, int(1), int(2));
        let mean = made::mean(words[5].parse().unwrap(), int(1));
        println!(
            "{} {} {} {} {:016x}",
            part.iter().map(i64::to_string).collect::<Vec<_>>().join(","),
            made::item(&numbers, int(3)),
            made::ordered(&pairs, words[4] == "1").join(","),
            made::names(&pairs).join(","),
            mean.to_bits()
        );
    }
}
