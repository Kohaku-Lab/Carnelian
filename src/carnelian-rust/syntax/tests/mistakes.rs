//! Mistakes, and what is read in spite of them.

use super::{lines, mistakes};

#[test]
fn what_is_not_there_yet_is_said() {
    let first = |line: &str| mistakes(&format!("def f():\n    {line}\n")).0.remove(0).1;

    assert_eq!(first("[a for a in b for c d]"), "`in` is missing after the name for each item");
    assert_eq!(first("f() = 1"), "only a name, a field or an item can be given a value");
    assert_eq!(first("a is b"), "`is` asks for the same place, and a value has no place here");
    assert_eq!(first("f(a=1, 2)"), "this comes after an argument with a name, and has none");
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
        (6, "a value is missing; here is the end of the line"),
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
fn the_old_raises_spelling_suggests_raise() {
    let file = crate::source::SourceFile::new(
        "old.crn",
        "def read(path: str) -> str raises IoError:\n    return path\n",
    );
    let (module, found) = crate::syntax::parse(&file);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, "the errors of a function follow `raise`");
    assert_eq!(found[0].repairs[0].write, "raise");
    assert_eq!(module.items.len(), 1);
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

#[test]
fn a_line_that_python_knows_and_this_does_not_yet() {
    let first = |text: &str| mistakes(text).0.remove(0).1;

    assert_eq!(
        first("from os import path\n"),
        "a file takes names from the standard library, Rust crates or other files"
    );
    assert_eq!(first("def f():\n    \"\"\"a\n"), "the text does not end; `\"\"\"` is missing");

    let formatted = first("def f() -> str:\n    return f\"\"\"a\n");
    assert_eq!(formatted, "the text does not end; `\"\"\"` is missing");

    assert_eq!(
        first("def f() -> str:\n    return \"a\" b\"b\"\n"),
        "str and bytes cannot be joined; put `b` before both, or neither"
    );
    assert_eq!(
        first("def f() -> bytes:\n    return b\"a\" \"b\"\n"),
        "bytes and str cannot be joined; put `b` before both, or neither"
    );
    assert_eq!(
        first("def f(x: str):\n    match x:\n        case \"a\" f\"{x}\":\n            pass\n"),
        "a case is a value that is written out, and not a formatted text"
    );
}

#[test]
fn a_text_in_rust_has_an_end() {
    let found = mistakes("def f():\n    rust:\n        \"a\n\ndef g():\n    pass\n").0;
    assert_eq!(found[0].1, "a text in this Rust does not end");

    // These quotes begin no text.
    let fine = "def f():\n    rust:\n        let a: &'static str; '\"'; '\\''; // \"\n\n\ndef g():\n    pass\n";
    assert_eq!(mistakes(fine).0, []);
}

#[test]
fn none_comes_last_in_a_type() {
    let found = mistakes("def f(x: int | None | str):\n    pass\n").0;
    assert_eq!(found[0].1, "`None` goes last");

    let message = "`None` stands behind another type; what gives nothing says nothing";
    for text in ["def f(x: None | int):", "def f() -> None | int:"] {
        assert_eq!(mistakes(&format!("{text}\n    pass\n")).0[0].1, message, "{text}");
    }
}

#[test]
fn a_function_that_returns_nothing_needs_no_arrow() {
    for text in ["def f() -> None:", "def f(cb: (int) -> None):"] {
        let found = mistakes(&format!("{text}\n    pass\n")).0;
        assert_eq!(found[0].1, "remove `-> None` when a function returns nothing");
        assert!(mistakes(&format!("{}\n    pass\n", text.replace(" -> None", ""))).0.is_empty());
    }
}
