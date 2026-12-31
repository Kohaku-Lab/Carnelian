//! Count words in a bounded work queue shared by two workers.

use std::thread::spawn;

use crossbeam_channel::{bounded, Receiver};

/// Drain pending documents until all senders have closed.
fn count(jobs: Receiver<String>) -> (usize, usize) {
    let separator = |c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c);
    let mut documents = 0;
    let mut words = 0;
    for text in jobs {
        documents += 1;
        words += text.split(separator).filter(|word| !word.is_empty()).count();
    }
    (documents, words)
}

/// Submit each argument as a document and combine both workers' totals.
fn main() {
    let (sender, left) = bounded::<String>(2);
    let right = left.clone();
    let first = spawn(move || count(left));
    let second = spawn(move || count(right));

    for document in std::env::args().skip(1) {
        sender.send(document).unwrap();
    }
    drop(sender);

    let (a, x) = first.join().unwrap();
    let (b, y) = second.join().unwrap();
    println!("documents {} words {}", a + b, x + y);
}
