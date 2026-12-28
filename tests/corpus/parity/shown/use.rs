fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (text, number) = line.split_once(';').unwrap();
        let text: String = text.split(' ').filter(|one| !one.is_empty()).map(letter).collect();
        println!("{}", made::answer(&text, number.parse().unwrap()));
    }
}

/// The character with this number.
fn letter(number: &str) -> char {
    char::from_u32(number.parse().unwrap()).unwrap()
}
