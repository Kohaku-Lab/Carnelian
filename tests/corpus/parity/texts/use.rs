fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (text, number) = line.split_once(';').unwrap();
        println!("{}", made::answer(text, number.parse().unwrap()));
    }
}
