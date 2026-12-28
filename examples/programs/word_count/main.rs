mod word_count;

use word_count::{count_words, report};

const TEXT: &str = "The tea is hot. The cup is not! Is the tea too hot, or is the cup too thin?";

fn main() {
    let ignored = ["the", "is", "or"].map(String::from);

    println!("{}\n", report(TEXT, &[], 3));
    println!("{}\n", report(TEXT, &ignored, 5));
    println!("tea: {}", count_words(TEXT, &ignored)["tea"]);
    println!("{}", report("...", &[], 5));
}
