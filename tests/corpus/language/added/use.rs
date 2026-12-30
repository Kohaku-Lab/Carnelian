use made::{areas, largest, Shape};
use std::rc::Rc;

fn main() {
    made::main();
    println!("{:?}", areas(&[Rc::new(2_i64), Rc::new("ab".to_owned())]));
    println!("{} {}", largest(&[1_i64, 5]), 3_i64.twice());
}
