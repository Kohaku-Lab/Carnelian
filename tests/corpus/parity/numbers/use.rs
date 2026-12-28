fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split(';').collect();
        let (a, b) = (words[0].parse().unwrap(), words[1].parse().unwrap());
        println!("{}", made::answer(a, b, words[2].parse().unwrap(), words[3].parse().unwrap()));
    }
}
