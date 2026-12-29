use made::{keeps, looks, opens, Queue};

fn main() {
    for line in looks().iter().chain(&keeps()).chain(&opens()) {
        println!("{line}");
    }
    let empty = Queue::new(vec![], Default::default());
    let Err(why) = empty.last() else {
        panic!("nobody waits there");
    };
    println!("{} {why} {}", empty.title(), why.message);
}
