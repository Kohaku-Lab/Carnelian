use made::{capped, doubled, Port, LIMIT, TAGS};

fn main() {
    let port = Port::default();
    TAGS.with(|tags| println!("{LIMIT} {:?} {} {}", tags.borrow(), made::PortRef::DEFAULT_PORT, port.number));
    println!("{} {}", capped(9), doubled());
}
