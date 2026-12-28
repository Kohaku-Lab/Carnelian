mod text_table;

use text_table::{cells, table};

const RIVERS: &str = "
    Nile, Africa, 6650
    Amazon, South America, 6400
    Yangtze, Asia, 6300
    Danube, Europe, 2850
    Unknown
";

fn main() {
    let header = ["River", "Continent", "Length in km"].map(String::from);
    println!("{}", table(&header, &cells(RIVERS, ",")));
}
