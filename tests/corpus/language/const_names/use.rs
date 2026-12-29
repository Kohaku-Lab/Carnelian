use made::{capped, doubled, Port, LIMIT, TAGS};

fn main() {
    let port = Port::default();
    println!("{LIMIT} {:?} {} {}", *TAGS, Port::DEFAULT_PORT, port.number);
    println!("{} {}", capped(9), doubled());
}
