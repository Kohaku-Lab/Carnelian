//! Elapsed nanoseconds for the generated shop and SQLite programs.

pub mod shop;
pub mod sql;

use std::time::Instant;

/// Read the file, rank the customers, format the result and release the events.
fn log() {
    let start = Instant::now();
    let events = shop::read_log("shop.log").unwrap();
    let best = shop::best_customers(&events, 2);
    let answer = format!("{}|{}", events.borrow().len(), best.borrow().join("|"));
    drop(events);
    drop(best);
    let elapsed = start.elapsed().as_nanos();
    println!("{elapsed}\t{answer}");
}

/// Time the transaction and the ordered read separately, then verify every field.
fn database() {
    let db = sql::database().unwrap();
    let start = Instant::now();
    sql::insert(&db, 10_000).unwrap();
    let write = start.elapsed().as_nanos();
    let start = Instant::now();
    let rows = sql::fetch(&db).unwrap();
    let read = start.elapsed().as_nanos();

    assert_eq!(rows.borrow().len(), 10_000);
    for (i, user) in rows.borrow().iter().enumerate() {
        assert_eq!(user.borrow().age, i as i64);
        assert_eq!(user.borrow().name, "user");
    }
    println!("{write}\t{read}");
}

/// Run the selected workload once in this process.
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("shop") => log(),
        Some("sqlite") => database(),
        _ => panic!("expected shop or sqlite"),
    }
}
