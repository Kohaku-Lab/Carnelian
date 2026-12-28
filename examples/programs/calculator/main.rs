mod calculator;

use calculator::calculate;

const FORMULAS: [&str; 9] = [
    "1 + 2 * 3",
    "(1 + 2) * 3",
    "-2 ^ 2 + 2 ^ 3 ^ 2",
    "2 * pi * radius",
    "1 / (radius - 2)",
    "2 * (3 + 4",
    "2 +",
    "2 3",
    "2 * height",
];

fn main() {
    let names = [("pi", std::f64::consts::PI), ("radius", 2.0)];
    let names = names.map(|(name, value)| (name.to_owned(), value)).into_iter().collect();

    for formula in FORMULAS {
        match calculate(formula, &names) {
            Ok(result) => println!("{formula} = {result}"),
            Err(error) => println!("{formula}: {error}"),
        }
    }
}
