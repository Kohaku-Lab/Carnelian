use made::{areas, largest, Shape};

fn main() {
    made::main();
    println!("{:?}", areas(&[Box::new(2_i64), Box::new("ab".to_owned())]));
    println!("{} {}", largest(&[1_i64, 5]), 3_i64.twice());
}
