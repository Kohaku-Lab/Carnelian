/// Writes the answer for each line of numbers and a name.
fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (numbers, text) = line.split_once(';').unwrap();
        let numbers: Vec<i64> = numbers.split_whitespace().map(|one| one.parse().unwrap()).collect();
        println!("{}", made::answer(&numbers, text));
    }
}
