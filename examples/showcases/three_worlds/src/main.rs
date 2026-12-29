//! Searches the sample log with the same query engine as Python.

use std::error::Error;
use std::process::ExitCode;

use _rs::matcher::{query, to_json};

/// Print the matches as JSON or report the invalid term and its cause.
fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let wanted = if words.is_empty() { "tmout".to_owned() } else { words.join(" ") };
    let lines: Vec<String> = include_str!("../logs.txt").lines().map(str::to_owned).collect();

    match query(&lines, &wanted) {
        Ok(results) => {
            println!("{}", to_json(&results));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Invalid term {:?}", error.text);
            if let Some(cause) = error.source() {
                eprintln!("{cause}");
            }
            ExitCode::FAILURE
        }
    }
}
