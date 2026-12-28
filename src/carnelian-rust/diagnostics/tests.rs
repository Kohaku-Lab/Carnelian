use super::{render, Diagnostic, Kind};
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
