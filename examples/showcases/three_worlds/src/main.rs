//! Searches the sample log and marks what was found: `cargo run -- level=error timeout`.

use std::error::Error;
use std::process::ExitCode;

use _rs::matcher::{query, to_json, Level, MatchResult};

/// The log that Python searches, too.
const LOGS: &str = include_str!("../logs.txt");

/// The color of a level, as a terminal takes it.
fn color(level: Level) -> &'static str {
    match level {
        Level::Debug => "90",
        Level::Info => "36",
        Level::Warn => "33",
        Level::Error => "31",
    }
}

/// The message with its spans in bold and underlined.
fn marked(found: &MatchResult) -> String {
    let mut text = String::new();
    for (at, sign) in found.entry.message.chars().enumerate() {
        let at = at as i64;
        if found.spans.iter().any(|span| span.0 == at) {
            text.push_str("\x1b[1;4m");
        }

        text.push(sign);
        if found.spans.iter().any(|span| span.1 == at + 1) {
            text.push_str("\x1b[0m");
        }
    }
    text
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let wanted = if words.is_empty() { "tmout".to_owned() } else { words.join(" ") };
    let lines: Vec<String> = LOGS.lines().map(str::to_owned).collect();

    let results = match query(&lines, &wanted) {
        Ok(results) => results,
        Err(error) => {
            eprintln!("cannot understand `{}`", error.text);
            if let Some(cause) = error.source() {
                eprintln!("{cause}");
            }
            return ExitCode::FAILURE;
        }
    };

    for found in &results {
        let (level, service) = (found.entry.level, &found.entry.service);
        let name = format!("{level:?}").to_uppercase();
        println!("\x1b[{}m{name:<5}\x1b[0m {service:<5} {}", color(level), marked(found));
    }
    println!("{} of {} lines for `{wanted}`", results.len(), lines.len());
    println!("{}", to_json(&results));
    ExitCode::SUCCESS
}
