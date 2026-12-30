fn main() {
    let words = made::words("a b").unwrap();
    words[0].more();
    println!("{words:?}");
    println!("{}", made::words("").unwrap_err());
    println!("{}", made::poem());
    made::nothing();
}
