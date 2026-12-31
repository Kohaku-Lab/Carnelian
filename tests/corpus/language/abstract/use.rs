use made::{bounds, changed, count, largest, CounterRef, LimitRef, LooseRef, Rule, StackRef};
use std::rc::Rc;

/// A rule that is written in Rust.
#[derive(Clone, Debug)]
struct Even;

impl carnelian_std::Apart for Even {
    fn apart_in(&self, _: &mut carnelian_std::Copies) -> Self {
        Self
    }
}

impl Rule for Even {
    fn allows(&self, value: i64) -> bool {
        value % 2 == 0
    }
}

fn main() {
    // A trait goes both ways.
    let rules: Vec<Rc<dyn Rule>> =
        vec![Rc::new(Even), Rc::new(LimitRef::new(3)), Rc::new(LooseRef::new(3, 2))];
    println!("{} {}", count(&rules, 4), count(&rules, 9));
    println!("{:?} {:?}", Even.passing(&[1, 2, 4]), rules[2].passing(&[4, 5, 6]));
    println!("{:?}", bounds(&[Rc::new(LimitRef::new(1)), Rc::new(LooseRef::new(1, 1))]));

    // Types that are left open take any type of Rust that can be copied.
    let stack = StackRef::new(vec!["a".to_owned()]);
    stack.push(&"b".to_owned());
    println!("{:?} {:?} {:?}", stack.top(), largest(&[2.5, 1.0]), largest::<u8>(&[]));
    let factor = 3;
    let scale: Rc<dyn Fn(&u8) -> u32> = Rc::new(move |one| u32::from(*one) * factor);
    println!("{:?}", changed(&[1_u8, 2], &scale));

    // What Python writes with special names has the names of Rust.
    let counter = CounterRef::new(" words ");
    counter.add("tea");
    counter.add("tea");
    println!("{counter} {}", counter.len());
}
