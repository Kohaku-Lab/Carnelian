//! What the log query engine does for Rust.

use std::error::Error;

use _rs::matcher::{fuzzy_match, parse, query, Level, MatchResult};

const LOGS: &str = include_str!("../logs.txt");

/// What a query finds in the sample log.
fn found(wanted: &str) -> Vec<MatchResult> {
    let lines: Vec<String> = LOGS.lines().map(str::to_owned).collect();
    query(&lines, wanted).unwrap()
}

/// The services of what a query finds, in its order.
fn services(wanted: &str) -> Vec<String> {
    found(wanted).into_iter().map(|one| one.entry.service).collect()
}

/// Read the level and service and leave the rest of the message intact.
#[test]
fn a_line_has_three_parts() {
    let entry = parse("info|api|asked for /reports|weekly").unwrap();
    assert_eq!((entry.level, entry.service.as_str()), (Level::Info, "api"));
    assert_eq!(entry.message, "asked for /reports|weekly");

    assert_eq!(parse("INFO|api").unwrap_err().text, "INFO|api");
    assert_eq!(parse("LOUD|api|hello").unwrap_err().text, "LOUD");
}

/// Prefer adjacent letters and reject a different order.
#[test]
fn letters_in_their_order_are_enough() {
    let entry = parse("ERROR|db|a timeout").unwrap();
    let one = fuzzy_match(&entry, "TMOUT").unwrap();
    assert_eq!(one.spans, [(2, 3), (4, 5), (6, 9)]);
    assert_eq!(one.score, 7);

    // In one piece it is worth more, wherever that begins.
    let whole = fuzzy_match(&parse("INFO|api|a lie by alice").unwrap(), "alice").unwrap();
    assert_eq!((whole.score, whole.spans), (9, vec![(9, 14)]));
    assert!(fuzzy_match(&entry, "tuomit").is_none());
}

/// Combine filters and rank the results.
#[test]
fn a_query_filters_and_searches() {
    assert_eq!(services("level=warn"), ["db", "api"]);
    assert_eq!(services("level=warn level=error service=db"), ["db", "db"]);
    assert_eq!(services(r"service=db regex=\d+ timeout"), ["db"]);
    assert_eq!(services("level=error alice"), [""; 0]);

    // The best comes first, though its line is a later one.
    let lines = ["INFO|far|a-l-i-c-e", "INFO|near|alice"].map(str::to_owned);
    assert_eq!(query(&lines, "alice").unwrap()[0].entry.service, "near");
}

/// Check Unicode and overlapping hits.
#[test]
fn spans_count_characters_and_do_not_overlap() {
    let entry = &found("regex=Zürich$")[0];
    assert_eq!(entry.spans, [(21, 27)]);
    assert_eq!(found("regex=timeout time")[0].spans, [(0, 7)]);
}

/// Preserve the regular expression error.
#[test]
fn a_wrong_pattern_keeps_its_cause() {
    let error = query(&[], "regex=(").unwrap_err();
    assert_eq!(error.text, "(");
    assert!(error.source().unwrap().to_string().contains("unclosed group"));
}
