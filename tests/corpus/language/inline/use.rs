use made::{as_written, byte_at, energy, move_all, moved, Point};

fn main() {
    println!("{}", energy(&[1.0, 2.0, 3.0]));

    let mut points = vec![Point::new(1.0, 2.0)];
    move_all(&mut points, 0.5);
    println!("{points:?} {}", moved(&points));
    println!("{} {}", byte_at("ab", 1).unwrap(), byte_at("ab", -1).unwrap_err());
    println!("{:?}", as_written());
}
