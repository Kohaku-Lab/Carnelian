use std::collections::BTreeMap;
use std::io;

struct Item {
    stock: i64,
    reserved: i64,
    threshold: i64,
}

impl Item {
    fn available(&self) -> i64 {
        self.stock - self.reserved
    }
}

fn number(text: &str) -> Result<i64, &'static str> {
    text.parse().map_err(|_| "invalid integer")
}

fn process<'a>(items: &mut BTreeMap<&'a str, Item>, line: &'a str) -> Result<(), String> {
    let mut words = line.split_ascii_whitespace();
    let Some(cmd) = words.next() else { return Ok(()) };
    let arity = match cmd {
        "ADD" => 3,
        "RESTOCK" | "RESERVE" | "RELEASE" | "SHIP" => 2,
        "STATUS" => 1,
        "LOW" | "SUMMARY" => 0,
        _ => return Err(format!("unknown command {cmd}")),
    };
    let args: Vec<_> = words.collect();
    if args.len() != arity {
        return Err(format!("invalid arguments for {cmd}"));
    }
    match cmd {
        "ADD" => {
            let sku = args[0];
            let stock = number(args[1])?;
            let threshold = number(args[2])?;
            if stock < 0 || threshold < 0 {
                return Err("invalid quantity".into());
            }
            if items.contains_key(sku) {
                return Err(format!("duplicate sku {sku}"));
            }
            items.insert(sku, Item { stock, reserved: 0, threshold });
        }
        "STATUS" => {
            let sku = args[0];
            let item = items.get(sku).ok_or_else(|| format!("unknown sku {sku}"))?;
            println!("{sku}: stock={} reserved={} available={} threshold={}",
                item.stock, item.reserved, item.available(), item.threshold);
        }
        "LOW" => {
            let mut found = false;
            for (sku, item) in items.iter() {
                if item.available() <= item.threshold {
                    found = true;
                    println!("LOW {sku} available={} threshold={}", item.available(), item.threshold);
                }
            }
            if !found {
                println!("LOW NONE");
            }
        }
        "SUMMARY" => {
            let stock: i64 = items.values().map(|i| i.stock).sum();
            let reserved: i64 = items.values().map(|i| i.reserved).sum();
            println!("SUMMARY skus={} stock={stock} reserved={reserved} available={}",
                items.len(), stock - reserved);
        }
        _ => {
            let sku = args[0];
            let qty = number(args[1])?;
            if qty <= 0 {
                return Err("invalid quantity".into());
            }
            let item = items.get_mut(sku).ok_or_else(|| format!("unknown sku {sku}"))?;
            match cmd {
                "RESTOCK" => item.stock += qty,
                "RESERVE" => {
                    if item.available() < qty {
                        return Err(format!("insufficient available for {sku}"));
                    }
                    item.reserved += qty;
                }
                "RELEASE" | "SHIP" => {
                    if item.reserved < qty {
                        return Err(format!("insufficient reserved for {sku}"));
                    }
                    item.reserved -= qty;
                    if cmd == "SHIP" {
                        item.stock -= qty;
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut items = BTreeMap::new();
    for (i, line) in input.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if let Err(error) = process(&mut items, line) {
            println!("ERROR line {}: {error}", i + 1);
        }
    }
    Ok(())
}
