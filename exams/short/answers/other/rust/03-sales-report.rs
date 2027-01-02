use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read};

fn nonblank(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.trim().is_empty())
}

fn validate(orders: &[Value]) -> bool {
    let mut seen = HashSet::new();
    let mut valid = true;
    for (i, order) in orders.iter().enumerate() {
        let mut error = |message: &str| {
            valid = false;
            println!("ERROR order {i}: {message}");
        };
        if !order.is_object() {
            error("must be an object");
            continue;
        }
        match nonblank(&order["id"]) {
            None => error("invalid id"),
            Some(id) if !seen.insert(id) => error(&format!("duplicate id {id}")),
            Some(_) => {}
        }
        if nonblank(&order["region"]).is_none() {
            error("invalid region");
        }
        if nonblank(&order["category"]).is_none() {
            error("invalid category");
        }
        if !order["unit_price"].as_f64().is_some_and(|p| p.is_finite() && p >= 0.0) {
            error("invalid unit_price");
        }
        if !order["quantity"].as_u64().is_some_and(|q| q > 0) {
            error("invalid quantity");
        }
        if !matches!(order["status"].as_str(), Some("paid" | "refunded" | "cancelled")) {
            error("invalid status");
        }
    }
    valid
}

#[derive(Default)]
struct Totals {
    orders: usize,
    units: u128,
    revenue: f64,
}

impl Totals {
    fn add(&mut self, units: u64, revenue: f64) {
        self.orders += 1;
        self.units += u128::from(units);
        self.revenue += revenue;
    }
}

fn report(currency: &str, orders: &[Value]) {
    let mut paid = Totals::default();
    let mut refunded = Totals::default();
    let mut cancelled = 0;
    let mut regions = BTreeMap::<&str, Totals>::new();
    let mut categories = BTreeMap::<&str, Totals>::new();
    for order in orders {
        let units = order["quantity"].as_u64().unwrap();
        let total = order["unit_price"].as_f64().unwrap() * units as f64;
        match order["status"].as_str().unwrap() {
            "paid" => {
                paid.add(units, total);
                let region = order["region"].as_str().unwrap();
                let category = order["category"].as_str().unwrap();
                regions.entry(region).or_default().add(units, total);
                categories.entry(category).or_default().add(units, total);
            }
            "refunded" => refunded.add(units, total),
            "cancelled" => cancelled += 1,
            _ => unreachable!(),
        }
    }
    let gross = paid.revenue;
    println!("TOTAL ORDERS: {} (paid={}, refunded={}, cancelled={cancelled})",
        orders.len(), paid.orders, refunded.orders);
    println!("GROSS REVENUE: {currency} {gross:.2}");
    println!("REFUNDED: {currency} {:.2}", refunded.revenue);
    println!("NET REVENUE: {currency} {:.2}", gross - refunded.revenue);
    println!("BY REGION");
    if regions.is_empty() {
        println!("  (none)");
    }
    for (name, t) in regions {
        let avg = t.revenue / t.orders as f64;
        println!("  {name}: orders={} units={} revenue={currency} {:.2} avg={currency} {avg:.2}",
            t.orders, t.units, t.revenue);
    }
    println!("BY CATEGORY");
    if categories.is_empty() {
        println!("  (none)");
    }
    let mut sorted: Vec<_> = categories.into_iter().collect();
    sorted.sort_by(|a, b| b.1.revenue.total_cmp(&a.1.revenue));
    for (name, t) in sorted {
        let share = if gross > 0.0 { t.revenue / gross * 100.0 } else { 0.0 };
        println!("  {name}: orders={} units={} revenue={currency} {:.2} share={share:.2}%",
            t.orders, t.units, t.revenue);
    }
}

fn process(input: &[u8]) -> Result<(), &'static str> {
    let root: Value = serde_json::from_slice(input).map_err(|_| "invalid json")?;
    if !root.is_object() {
        return Err("root must be an object");
    }
    let currency = nonblank(&root["currency"]).ok_or("invalid field currency")?;
    let orders = root["orders"].as_array().ok_or("invalid field orders")?;
    if validate(orders) {
        report(currency, orders);
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    if let Err(message) = process(&input) {
        println!("ERROR: {message}");
    }
    Ok(())
}
