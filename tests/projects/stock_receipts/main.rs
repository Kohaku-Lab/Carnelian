//! Receive batches of stock and print items below the reorder level.

use rusqlite::{Connection, Result, Row};

/// A stock count for one product.
struct Item {
    name: String,
    units: i64,
}

impl Item {
    /// A line in an incoming shipment.
    fn new(name: &str, units: i64) -> Self {
        Self { name: name.to_owned(), units }
    }
}

/// Record a whole shipment or none of it.
fn receive(db: &mut Connection, shipment: &[Item]) -> Result<()> {
    let tx = db.transaction()?;
    for item in shipment {
        tx.execute("INSERT INTO stock VALUES (?1, ?2)", (&item.name, item.units))?;
    }
    tx.commit()
}

/// Read one stock record.
fn product(row: &Row<'_>) -> Result<Item> {
    Ok(Item { name: row.get("name")?, units: row.get("units")? })
}

/// Products below the threshold, in shelf order.
fn reorder(db: &Connection, limit: i64) -> Result<Vec<Item>> {
    let mut query = db.prepare("SELECT name, units FROM stock WHERE units < ?1 ORDER BY name")?;
    let products = query.query_map((limit,), product)?;
    products.collect()
}

/// A duplicate product rejects the second shipment, including the rice.
fn main() -> Result<()> {
    let mut db = Connection::open_in_memory()?;
    db.execute("CREATE TABLE stock (name TEXT PRIMARY KEY, units INTEGER NOT NULL)", ())?;
    receive(&mut db, &[Item::new("tea", 4), Item::new("milk", 2), Item::new("flour", 9)])?;

    if let Err(error) = receive(&mut db, &[Item::new("rice", 1), Item::new("tea", 3)]) {
        assert!(error.to_string().contains("UNIQUE"));
        println!("shipment rejected");
    }

    for item in reorder(&db, 5)? {
        println!("{} {}", item.name, item.units);
    }
    Ok(())
}
