fn main() {
    made::main();
    let (tenth, wide): (f32, f64) = (made::TENTH, made::WIDE);
    println!("{} {} {}", tenth == 0.1, wide == f64::from(0.1_f32), i64::from(made::SMALL) + made::ONE);
    println!("{:?} {}", made::State::new(300, 1).limit, made::State::new(2, 1).bits);
}
