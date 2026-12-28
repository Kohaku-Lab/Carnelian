mod heat;

use heat::{moments_until_steady, picture, plate, spread};

fn main() {
    let start = plate(24, 9);
    println!("{}\n", picture(&start));

    let mut now = start.clone();
    for _ in 0..40 {
        now = spread(&now, 0.2);
    }
    println!("{}\n", picture(&now));
    println!("steady after {} moments", moments_until_steady(&start, 0.1));
}
