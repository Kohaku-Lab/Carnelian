fn main() {
    made::main();
    let (tenth, wide): (f32, f64) = (made::TENTH, made::WIDE);
    println!("{} {} {}", tenth == 0.1, wide == f64::from(0.1_f32), i64::from(made::SMALL) + made::ONE);
    println!("{:?} {}", made::State::new(300, 1).limit, made::State::new(2, 1).bits);

    println!("{} {} {}", made::room_for(u64::from(5_u8), 1, 1), made::room_for(1 << 40, 255, -2), made::room_for(200, 1, 1));
    println!("{}", made::room_for(u64::MAX, 3, 0));
}
