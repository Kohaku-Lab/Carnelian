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
    let read = module.items.iter().map(|one| one.name().text.clone()).collect();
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
fn classes_lists_and_lambdas_stay_as_they_are() {
    let classes = lines(&[
        "class User:",
        "    name: str",
        "    score: float = -1.5",
        "    tags: list[list[str]] = []",
        "",
        "",
        "class Nothing:",
        "    pass",
    ]);

    let function = lines(&[
        "",
        "",
        "def top(users: list[User], limit: int = 10) -> list[str]:",
        "    active: list[User] = [u for u in users if u.active if u.old]",
        "    active.sort(key=lambda u: u.score * 2e-3, reverse=True)",
        "    first = User(\"a \\\"b\\\"\\n\", 1.0).name",
        "    return [u.name for u in active[:limit]]",
    ]);

    let text = classes + &function;
    assert_eq!(again(&text), text);
}

#[test]
fn errors_stay_as_they_are() {
    let class = "class ConfigError(Exception):\n    pass\n\n\n";
    let functions = lines(&[
        "def load(path: str) -> int raises ConfigError, ParseError:",
        "    text = read(path) or raise ConfigError(\"no\")",
        "    raise ConfigError(path)",
        "    return int(text) + 1 or raise",
        "",
        "",
        "def check() raises ConfigError:",
        "    (load(\"a\") or stop) + 1",
    ]);

    let text = class.to_owned() + &functions;
    assert_eq!(again(&text), text);
}

/// Values that need the brackets they have, and no others.
const LOGIC: [&str; 12] = [
    "not a == b and c or d",
    "(not a) == b",
    "(a or b) and c",
    "a < b <= c != d",
    "(a < b) < c",
    "a in b and c not in d",
    "-a + 1 > b * 2",
    "a if b or c else d if e else f",
    "(a if b else c) or d",
    "f(x) or raise or stop",
    "[a if b else c for a in b or c if d or e if (f if g else h)]",
    "(lambda: a) or b",
];

#[test]
fn logic_binds_as_in_python() {
    for text in LOGIC {
        assert_eq!(value_again(text), text);
    }

    assert_eq!(value_again("(a and b) or (c == (d))"), "a and b or c == d");
}

#[test]
fn a_number_ends_where_a_name_or_a_dot_begins() {
    assert_eq!(value_again("1.5e3 + 1_000 * 2E-1"), "1.5e3 + 1000 * 2E-1");
    assert_eq!(value_again("xs[1].e2"), "xs[1].e2");
    assert_eq!(value_again("1 .x"), "1.x");
}

#[test]
fn parts_of_a_list_keep_their_ends() {
    for text in ["xs[1:2]", "xs[:2]", "xs[1:]", "xs[:]", "xs[-1]", "xs[a + 1:][0]"] {
        assert_eq!(value_again(text), text);
    }
}

#[test]
fn a_text_in_either_quotes_is_the_same() {
    assert_eq!(value_again(r#"'a "b" \'c\'\\'"#), r#""a \"b\" 'c'\\""#);
}

#[test]
fn a_text_and_its_escapes_are_whole() {
    let first = |text: &str| mistakes(&format!("def f():\n    x = {text}\n")).0.remove(0).1;

    assert_eq!(first("\"abc"), "the text does not end; `\"` is missing");
    assert_eq!(first(r#""\q""#), r"`\q` means nothing; a backslash is `\\`");
}

#[test]
fn what_is_not_there_yet_is_said() {
    let first = |line: &str| mistakes(&format!("def f():\n    {line}\n")).0.remove(0).1;

    assert_eq!(first("xs[1:2:3]"), "a slice has a start and an end, and no step yet");
    assert_eq!(first("[a for a in b for c in d]"), "a list is built from one `for` so far");
    assert_eq!(first("a.b = 1"), "only a name can be given a value");
    assert_eq!(first("a is b"), "`is` asks for the same place, and a value has no place here");
    assert_eq!(first("f(a=1, 2)"), "this comes after an argument with a name, and has none");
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
