use made::*;

fn main() {
    println!("{:?}", first_number("a 12 b 3"));
    println!("{:?} {}", first_number("none"), first_number("none").unwrap_err());

    println!("{:?}", words("ab 1 cd,ef"));
    println!("{:?} {:?}", year("on 2026-12-29."), year("today"));

    let vowels = pattern(&["a".to_owned(), "e".to_owned()]).unwrap();
    println!("{} {}", count(&vowels, "beads"), longest(&vowels, "beads"));
    println!("{} {}", later(&vowels, "abe", 1), later(&vowels, "xyz", 0));
    println!("{:?}", pieces("a, b ,c"));

    println!("{}", tell("z+").unwrap());
    println!("{}", tell("(").is_err());
    println!("{}", hidden(&vowels, "beads"));
    println!("{:?} {:?}", kept(&vowels, "tea"), kept(&vowels, "xyz"));
    println!("{:?}", first_line(&vowels, &["x".to_owned(), "a".to_owned(), "be".to_owned()]));
}
