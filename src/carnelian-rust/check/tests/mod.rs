//! Checks of the accepted language and the diagnostics for rejected programs.

mod python;

use super::{check, Near};
use crate::imports::Apis;
use crate::source::SourceFile;
use crate::syntax::parse;

/// A mistake as the tests compare it.
#[derive(Debug, PartialEq)]
struct Said {
    /// The words it is about.
    words: String,
    message: String,
    /// What the first repair writes.
    repair: String,
}

/// A mistake that is expected.
fn said(words: &str, message: &str, repair: &str) -> Said {
    Said { words: words.to_owned(), message: message.to_owned(), repair: repair.to_owned() }
}

/// Everything that is wrong with a file whose form is right.
fn mistakes(text: &str) -> Vec<Said> {
    let file = SourceFile::new("a.crn", text);
    let (module, found) = parse(&file);
    assert!(found.is_empty(), "{found:?}");

    let (_, found, _) = check(&module, &file, &Apis::new(), &Near::new());
    found
        .iter()
        .map(|one| {
            let repair = one.repairs.first().map_or("", |repair| &repair.write);
            said(&file.text[one.span.start..one.span.end], &one.message, repair)
        })
        .collect()
}

/// The one mistake of a line in a function that takes `amount: int` and gives int.
fn mistake(line: &str) -> Said {
    let around = [
        "def add(a: int, b: int) -> int:",
        "    return a + b",
        "def nothing():",
        "    pass",
        "def f(amount: int) -> int:",
    ];

    let mut found = mistakes(&format!("{}\n    {line}\n", around.join("\n")));
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn a_right_program_has_no_mistake() {
    let text = [
        "def f(a: int) -> int:",
        "    g()",
        "    return -a * h(a, 2)",
        "def g():",
        "    return",
        "def h(a: int, b: int) -> int:",
        "    return a - b",
    ];

    assert_eq!(mistakes(&text.join("\n")), []);
}

#[test]
fn a_call_inside_an_unused_value_still_runs() {
    let text = "def send(x: int) -> int:
    print(x)
    return x

def actions():
    xs = [1, 2]
    [send(x) for x in xs]
    xs.pop() + 1
    _ = sorted(xs)
    pass
";
    assert_eq!(mistakes(text), []);
}

#[test]
fn a_name_that_is_not_there_gets_the_nearest() {
    assert_eq!(mistake("return amuont"), said("amuont", "there is no `amuont` here", "amount"));
    assert_eq!(mistake("return ad(1, 2)"), said("ad", "there is no function `ad`", "add"));
    assert_eq!(mistake("return zebra"), said("zebra", "there is no `zebra` here", ""));

    let wrong_type = mistakes("def f(a: imt):\n    pass\n");
    assert_eq!(wrong_type, [said("imt", "there is no type `imt`", "int")]);
}

#[test]
fn a_function_gives_what_it_says() {
    let message = "the function gives int, and this is None";
    assert_eq!(mistake("return nothing()"), said("nothing()", message, ""));
    assert_eq!(mistake("return"), said("return", message, ""));

    assert_eq!(mistake("pass"), said("f", "`f` can end without giving int", "return ..."));

    let unsaid = mistakes("def f():\n    return 1\n");
    let message = "this gives int, and the function gives nothing";
    assert_eq!(unsaid, [said("1", message, "-> int:")]);
}

#[test]
fn a_call_gives_what_the_function_takes() {
    let message = "`add` also needs `b`";
    assert_eq!(mistake("return add(1)"), said("add(1)", message, "add(a: int, b: int)"));

    let message = "`b` is int, and this is None";
    assert_eq!(mistake("return add(1, nothing())"), said("nothing()", message, ""));
}

#[test]
fn only_a_function_is_called() {
    let message = "`amount` is a value here, and only a function can be called";
    assert_eq!(mistake("return amount(1)"), said("amount", message, ""));

    assert_eq!(mistake("return 1(2)"), said("1", "only a function can be called", ""));

    let message = "`add` is a function, and here a value is needed";
    assert_eq!(mistake("return add"), said("add", message, "add(...)"));
}

#[test]
fn arithmetic_is_done_with_numbers() {
    let message = "`+` works with int and float, and this is None";
    assert_eq!(mistake("return 1 + nothing()"), said("nothing()", message, ""));

    let message = "`-` works with int and float, and this is None";
    assert_eq!(mistake("return -nothing()"), said("nothing()", message, ""));
}

#[test]
fn a_number_fits_into_int() {
    let too_large = mistake("return 9223372036854775808");
    assert!(too_large.message.starts_with("this does not fit into int"));

    assert_eq!(mistakes("def f() -> int:\n    return -9223372036854775808\n"), []);
}

#[test]
fn what_follows_from_a_mistake_is_not_said() {
    assert_eq!(mistake("return add(zebra, 1) * 2").words, "zebra");
    assert_eq!(mistake("return -zebra(amount) + 1").words, "zebra");
}

/// Special methods whose generated Rust names are also available as ordinary names.
const SPECIAL: [(&str, &str); 26] = [
    ("str", "text"),
    ("int", "integer"),
    ("float", "floating"),
    ("abs", "absolute"),
    ("repr", "repr"),
    ("eq", "equals"),
    ("hash", "hashed"),
    ("lt", "is_less"),
    ("le", "is_at_most"),
    ("len", "len"),
    ("bool", "is_true"),
    ("contains", "contains"),
    ("getitem", "item"),
    ("setitem", "set_item"),
    ("call", "call"),
    ("iter", "items"),
    ("enter", "enter"),
    ("exit", "exit"),
    ("neg", "negated"),
    ("add", "plus"),
    ("sub", "minus"),
    ("mul", "times"),
    ("truediv", "divided"),
    ("floordiv", "floor_divided"),
    ("mod", "remainder"),
    ("pow", "power"),
];

/// A special method and its Rust name conflict in either order.
#[test]
fn special_methods_need_their_rust_names() {
    for (name, plain) in SPECIAL {
        let special = format!("__{name}__");
        let message = format!("`{special}` and `{plain}` have the same name in Rust");
        let method = |name: &str| format!("    def {name}(self):\n        pass\n");
        let (a, b) = (method(&special), method(plain));

        for (first, last, where_at) in [(&a, &b, plain), (&b, &a, special.as_str())] {
            let errors = mistakes(&format!("class A:\n    x: int\n{first}{last}"));
            let wanted = said(where_at, &message, &format!("my_{plain}"));
            assert!(errors.contains(&wanted), "{special}: {errors:?}");
        }
    }
}

#[test]
fn a_name_stands_for_one_thing() {
    let found = mistakes("def f(a: int, a: int):\n    pass\n\ndef f():\n    pass\n");

    let messages: Vec<&str> = found.iter().map(|one| one.message.as_str()).collect();
    assert_eq!(messages, ["there are two parameters `a`", "there is another `f` above"]);
}
