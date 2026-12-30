use made::{keeps, looks, opens, QueueRef};

fn main() {
    for line in looks().iter().chain(&keeps()).chain(&opens()) {
        println!("{line}");
    }
    let empty = QueueRef::new(Default::default(), Default::default());
    let Err(why) = empty.last() else {
        panic!("nobody waits there");
    };
    println!("{} {why} {}", empty.title(), why.message);
}
