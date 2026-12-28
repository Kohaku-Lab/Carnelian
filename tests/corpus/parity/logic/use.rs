fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split(';').collect();
        let [a, b, c] = [0, 1, 2].map(|at| words[at].parse::<i64>().unwrap());
        let x: f64 = words[3].parse().unwrap();
        let text = words[4];
        let numbers: Vec<i64> =
            words[5].split(',').filter(|one| !one.is_empty()).map(|one| one.parse().unwrap()).collect();

        println!(
            "{:?} {:?} {:?} {:?} {} {:?} {:?}",
            made::ordered(a, b, x),
            made::chained(a, b, c),
            made::either(a, b, text),
            made::r#true(a, x, text, &numbers),
            made::chosen(a, b, text),
            made::found(a, text, &numbers),
            made::kept(&numbers, a)
        );
    }
}
