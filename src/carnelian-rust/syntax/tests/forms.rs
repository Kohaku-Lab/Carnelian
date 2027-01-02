//! Programs that are read and written again.

use super::{again, lines, mistakes, value_again};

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
fn callback_errors_stay_with_their_function_type() {
    let text = lines(&[
        "type Read = (str) -> str raise IoError, ParseError",
        "",
        "",
        "def wrap(f: ((str) -> str raise IoError, ParseError)) -> ((str) -> str raise IoError):",
        "    return f",
        "",
        "",
        "def each(f: (str) raise IoError, text: str):",
        "    f(text) or stop",
    ]);

    assert_eq!(again(&text), text);
}

#[test]
fn extra_groups_around_one_callback_collapse_to_one_pair() {
    let declarations = [
        "type Test = ((str) -> bool)",
        "type Maybe = ((str) -> bool) | None",
        "type Notify = ((mutable Box) -> None)",
        "type Sink = ((str) -> bool) -> None",
        "type Apply = ((str) -> bool) -> int",
        "type Nothing = (())",
        "type Steps = list[((int) -> int)]",
    ];

    for text in declarations {
        let once = format!("{text}\n");
        assert_eq!(again(&once), once);
    }

    let many = "def pick(f: (((str) -> bool))) -> (((str) -> bool)) raise IoError:\n    return f\n";
    let one = "def pick(f: ((str) -> bool)) -> ((str) -> bool) raise IoError:\n    return f\n";
    assert_eq!(again(many), one);
    assert_eq!(again(one), one);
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
        "def load(path: str) -> int raise ConfigError, ParseError:",
        "    text = read(path) or raise ConfigError(\"no\")",
        "    raise ConfigError(path)",
        "    return int(text) + 1 or raise",
        "",
        "",
        "def check() raise ConfigError:",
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
    assert_eq!(value_again("5.is_even()"), "5.is_even()");
    assert_eq!(value_again("5.e2"), "5.0e2");
    assert_eq!(value_again("5. if ok else .5"), "5.0 if ok else 0.5");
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
    assert_eq!(
        first(r#""\q""#),
        r"`\q` means nothing here; use a raw literal or write `\\` for a backslash"
    );
}

#[test]
fn the_flow_of_a_function_stays_as_it_is() {
    let method = lines(&[
        "class Shop:",
        "    items: dict[str, list[int]] = {}",
        "",
        "    def add(mutable self, name: own str, mutable other: list[int]):",
        "        self.items[name] = other",
        "        self.count += 1",
        "",
        "    def size(self) -> int:",
        "        return 2 ** -self.count ** 2 % 3 // 4 / 5",
    ]);

    let function = lines(&[
        "",
        "",
        "def go(shop: Shop):",
        "    for at, (name, _) in enumerate(shop.items):",
        "        if at == 0 or name:",
        "            continue",
        "        elif (-at) ** 2:",
        "            break",
    ]);

    let rest = lines(&[
        "        else:",
        "            while not at:",
        "                del shop.items[name]",
        "    x = {a: b for a, b in shop.pairs if a}",
    ]);

    let text = method + &function + &rest;
    assert_eq!(again(&text), text);
}

#[test]
fn values_in_a_text_are_values() {
    for text in [
        r#"f"a {b + 1:.2f} {{c}} {d["e"]}""#,
        r#"f"{(lambda: 1)}{a if b else c}{x:>10}""#,
        r#"f"\"{"}"}\" {f"{a}"}""#,
        r#"f"""#,
        r#"sum(x for x in y if z) + len({})"#,
    ] {
        assert_eq!(value_again(text), text);
    }

    let first = |text: &str| mistakes(&format!("def f():\n    x = {text}\n")).0.remove(0).1;
    assert_eq!(first(r#"f"a {b""#), "the value does not end; `}` is missing");
    assert_eq!(first(r#"f"a } b""#), "a `}` in such a text is written `}}`");
    assert_eq!(first(r#"f"a {b"#), "the value does not end; `}` is missing");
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
fn a_text_on_the_first_line_says_what_it_is_for() {
    let text = lines(&["\"\"\"A file.\"\"\"", "", "", "def f():", "    '''Does nothing.'''"]);
    let written =
        lines(&["\"\"\"A file.\"\"\"", "", "", "def f():", "    \"\"\"Does nothing.\"\"\""]);
    assert_eq!(again(&text), written);
}

#[test]
fn such_a_text_loses_the_space_that_its_lines_share() {
    let doc = ["    \"\"\"", "    Several lines.", "", "        deeper", "    \"\"\""];
    let text = lines(&[&["class A:"], &doc[..], &["    size: int"]].concat());

    let doc = ["    \"\"\"Several lines.", "", "        deeper", "    \"\"\"", ""];
    let written = lines(&[&["class A:"], &doc[..], &["    size: int"]].concat());
    assert_eq!(again(&text), written);
}

#[test]
fn a_text_between_three_quotes_has_several_lines() {
    let text = "\"\"\"a \"b\"\n  c\\\n d\"\"\"";
    assert_eq!(value_again(text), r#""a \"b\"\n  c d""#);
}
