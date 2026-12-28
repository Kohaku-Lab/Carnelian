use super::{parse, write};
use crate::source::SourceFile;

/// Lines as a text.
fn lines(all: &[&str]) -> String {
    all.iter().map(|one| format!("{one}\n")).collect()
}

/// The line and the message of each mistake, and the names of the functions that were read.
fn mistakes(text: &str) -> (Vec<(usize, String)>, Vec<String>) {
    let file = SourceFile::new("a.crn", text);
    let (module, found) = parse(&file);

    let said =
        found.into_iter().map(|one| (file.place(one.span.start).line, one.message)).collect();
    let read = module.functions.into_iter().map(|one| one.name.text).collect();
    (said, read)
}

/// The text of a file that has no mistake, read and written again.
fn again(text: &str) -> String {
    let (module, found) = parse(&SourceFile::new("a.crn", text));
    assert!(found.is_empty(), "{found:?}");
    write(&module)
}

/// A value, read and written again.
fn value_again(text: &str) -> String {
    let written = again(&format!("def f():\n    return {text}\n"));
    written.trim().rsplit("return ").next().unwrap().to_owned()
}

#[test]
fn a_file_in_its_own_form_stays_as_it_is() {
    let text = lines(&[
        "def add(a: int, b: int) -> int:",
        "    return a + b",
        "",
        "",
        "def nothing():",
        "    pass",
        "    add(1, 2)",
        "    return",
    ]);

    assert_eq!(again(&text), text);
}

#[test]
fn brackets_stay_only_where_they_change_something() {
    assert_eq!(value_again("(a + b) * c"), "(a + b) * c");
    assert_eq!(value_again("(a * b) + c"), "a * b + c");
    assert_eq!(value_again("a - (b - c)"), "a - (b - c)");
    assert_eq!(value_again("(a - b) - c"), "a - b - c");
    assert_eq!(value_again("-(a + b) * -c"), "-(a + b) * -c");
}

#[test]
fn comments_blank_lines_and_open_brackets_change_nothing() {
    let text = lines(&[
        "# one",
        "def f(",
        "    a: int,  # two",
        "  b: int,",
        ") -> int:",
        "",
        "    # three",
        "    return (",
        "  a",
        "+ b)",
    ]);

    assert_eq!(again(&text), "def f(a: int, b: int) -> int:\n    return a + b\n");
}

#[test]
fn a_file_may_end_without_a_line_end() {
    assert_eq!(again("def f():\n    pass"), "def f():\n    pass\n");
}

#[test]
fn every_mistake_is_said_and_the_rest_is_read() {
    let text = lines(&[
        "def f(a):",
        "    return a",
        "def g(a: int) -> int",
        "    return a",
        "def h() -> int:",
        "    return +",
        "    return 1",
        "def last():",
        "    pass",
    ]);

    let (said, read) = mistakes(&text);

    let expected = [
        (1, "the parameter `a` has no type"),
        (3, "`:` is missing at the end of the line"),
        (6, "a value is missing; here is `+`"),
    ];
    assert_eq!(said, expected.map(|(line, message)| (line, message.to_owned())));
    assert_eq!(read, ["h", "last"]);
}

#[test]
fn indentation_that_fits_nothing_is_said() {
    let first = |text: &str| mistakes(text).0.remove(0);

    assert_eq!(first("def f():\npass\n"), (1, "the function has no lines below it".to_owned()));
    assert_eq!(
        first("def f():\n        pass\n    pass\n"),
        (3, "this line is as deep as no line above it".to_owned())
    );
    assert!(first("def f():\n\tpass\n").1.contains("tab"));
}

#[test]
fn deeper_lines_are_one_mistake_and_the_next_function_is_read() {
    let (said, read) = mistakes("def f():\n    pass\n        pass\n\ndef g():\n    pass\n");

    assert_eq!(said, [(3, "this line is deeper than the one above it".to_owned())]);
    assert_eq!(read, ["f", "g"]);
}

#[test]
fn an_open_bracket_ends_before_the_next_function() {
    let (said, read) = mistakes(
        "def f():
    g(1

def g(a):
    pass

def h():
    pass
",
    );

    let expected =
        [(2, "`)` is missing after the arguments"), (4, "the parameter `a` has no type")];
    assert_eq!(said, expected.map(|(line, message)| (line, message.to_owned())));
    assert_eq!(read, ["f", "h"]);
}

#[test]
fn a_keyword_is_no_name() {
    let (said, _) = mistakes("def raise():\n    pass\n");

    let message = "`raise` is a word of the language and cannot name the function";
    assert_eq!(said, [(1, message.to_owned())]);
}

#[test]
fn the_parser_ends_on_any_text() {
    let whole = "def f(a: int) -> int:\n    return (a + 1) * f(-a)\n";
    for end in 0..=whole.len() {
        mistakes(&whole[..end]);
        mistakes(&whole[end..]);
    }

    for text in [")", "    x", "é $ 1", "\n\n", "def f():\n   \n", "def f():\n  (\n)\n x"] {
        mistakes(text);
    }
}
