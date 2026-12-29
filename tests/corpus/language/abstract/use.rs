use made::{bounds, changed, count, largest, Counter, Limit, Loose, Rule, Stack};

/// A rule that is written in Rust.
#[derive(Clone, Debug)]
struct Even;

impl Rule for Even {
    fn allows(&self, value: i64) -> bool {
        value % 2 == 0
    }
}

fn main() {
    // A trait goes both ways.
    let rules: Vec<Box<dyn Rule>> =
        vec![Box::new(Even), Box::new(Limit::new(3)), Box::new(Loose::new(3, 2))];
    println!("{} {}", count(&rules, 4), count(&rules, 9));
    println!("{:?} {:?}", Even.passing(&[1, 2, 4]), rules[2].passing(&[4, 5, 6]));
    println!("{:?}", bounds(&[Box::new(Limit::new(1)), Box::new(Loose::new(1, 1))]));

    // Types that are left open take any type of Rust that can be copied.
    let mut stack = Stack::new(vec!["a"]);
    stack.push("b");
    println!("{:?} {:?} {:?}", stack.top(), largest(&[2.5, 1.0]), largest::<u8>(&[]));
    let factor = 3;
    println!("{:?}", changed(&[1_u8, 2], &|one| u32::from(*one) * factor));

    // What Python writes with special names has the names of Rust.
    let mut counter = Counter::new(" words ");
    counter.add("tea");
    counter.add("tea");
    println!("{counter} {}", counter.len());
}
