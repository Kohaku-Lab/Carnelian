use super::{render, Diagnostic, Edit, Kind};
use crate::source::{SourceFile, Span};

#[test]
fn the_mark_stands_under_the_words_it_is_about() {
    let file = SourceFile::new("a.crn", "名字 = nmae\n");
    let start = file.text.find("nmae").unwrap();
    let wrong = Diagnostic::new(Kind::Name, Span::new(start, start + 4), "there is no `nmae`")
        .or("the nearest name", "name")
        .or("a new one", "nmae = ...");

    let expected = [
        "a.crn:1:6: name: there is no `nmae`",
        "  |",
        "1 | 名字 = nmae",
        "  |        ^^^^",
        "  = the nearest name: name",
        "  = a new one:        nmae = ...",
        "",
    ];
    assert_eq!(render(&wrong, &file), expected.join("\n"));
}

#[test]
fn a_place_without_width_still_gets_a_mark() {
    let file = SourceFile::new("a.crn", "def f(");
    let wrong = Diagnostic::new(Kind::Syntax, Span::new(6, 6), "the file ends here");

    assert!(render(&wrong, &file).ends_with("1 | def f(\n  |       ^\n"));
}

#[test]
fn a_mark_over_several_lines_ends_with_the_first() {
    let file = SourceFile::new("a.crn", "add(1,\n    2)\n");
    let wrong = Diagnostic::new(Kind::Type, Span::new(0, 13), "wrong");

    assert!(render(&wrong, &file).ends_with("1 | add(1,\n  | ^^^^^^\n"));
}

/// What `ab cd` is after changes at these places.
fn edited(changes: &[(usize, usize, &str)]) -> Option<String> {
    let change =
        |(start, end, new): &(usize, usize, &str)| (Span::new(*start, *end), (*new).to_owned());
    Edit { changes: changes.iter().map(change).collect(), keeps: true }.apply("ab cd")
}

#[test]
fn an_edit_makes_all_its_changes_at_once() {
    let made = edited(&[(5, 5, ")"), (3, 3, "("), (0, 2, "x")]);
    assert_eq!(made.as_deref(), Some("x (cd)"));

    // What is written at the same place stays in order.
    assert_eq!(edited(&[(2, 2, "1"), (2, 2, "2")]).as_deref(), Some("ab12 cd"));
}

#[test]
fn an_edit_whose_places_meet_or_are_not_there_makes_nothing() {
    assert_eq!(edited(&[(0, 3, "x"), (2, 4, "y")]), None);
    assert_eq!(edited(&[(4, 9, "x")]), None);
}
