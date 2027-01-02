//! Inventory of the language for the Python decorator, from the same tables and checker.

use std::collections::BTreeSet;

use crate::check::{check_target, Near};
use crate::imports::{Apis, PointerBytes};
use crate::source::SourceFile;
use crate::syntax::parse;
use crate::syntax::tree::{Comparison, Item, Op, Unary};
use crate::types::builtins::{Function, Method};
use crate::types::{Integers, Numbers, Type};

/// The Python-facing types. Container parameters stand for homogeneous values, not examples
/// of particular Python inputs. The separate None literal exercises optional comparisons.
const TYPES: [&str; 10] = [
    "bool",
    "int",
    "float",
    "str",
    "bytes",
    "list[int]",
    "dict[int, int]",
    "set[int]",
    "tuple[int, int]",
    "int | None",
];

/// The Python dispatcher's operation decisions.
const TABLE: &str = include_str!("operations.tsv");

/// The declared operations, including those that only work inside .crn files.
fn names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (name, _) in Function::ALL {
        names.insert(format!("builtin:{name}"));
    }

    let int = || Box::new(Type::Int);
    let pair = Type::Tuple(vec![Type::Int, Type::Int]);
    let types = [
        ("int", Type::Int),
        ("float", Type::Float),
        ("bytes", Type::Bytes),
        ("str", Type::Str),
        ("list", Type::List(int())),
        ("set", Type::Set(int())),
        ("dict", Type::Dict(int(), int())),
        ("tuple", pair),
    ];

    for (prefix, ty) in types {
        for (name, _) in Method::of(&ty) {
            names.insert(format!("method:{prefix}.{name}"));
        }
    }

    let file = crate::stdlib::source("math").unwrap();
    let (module, errors) = parse(&file);
    assert!(errors.is_empty());

    for item in &module.items {
        let name = match item {
            Item::Function(f) => &f.name.text,
            Item::Const(c) => &c.name.text,
            other => panic!("decide how to expose {other:?}"),
        };
        if !name.starts_with('_') {
            names.insert(format!("math:{name}"));
        }
    }
    names
}

/// Keep a union over the normal and unbounded integer settings. A combination accepted by
/// the former only still needs an explicit decision for the decorator.
fn accepted(text: &str) -> bool {
    let file = SourceFile::new("python.crn", text);
    let (module, errors) = parse(&file);
    if !errors.is_empty() {
        return false;
    }
    [Integers::Big, Integers::I64].into_iter().any(|int| {
        let numbers = Numbers { int: Some(int), float: None };
        let platform = PointerBytes::default();
        let (_, errors, _) =
            check_target(&module, &file, &Apis::new(), &Near::new(), platform, numbers);
        errors.is_empty()
    })
}

/// A typed operation that Carnelian accepts.
fn probe(rows: &mut BTreeSet<String>, key: String, params: &str, body: &str) {
    if accepted(&format!("def probe({params}):\n    {body}\n")) {
        assert!(rows.insert(key));
    }
}

/// The checker, not a Python table of type rules, decides which pairs have a meaning.
fn operators(rows: &mut BTreeSet<String>) {
    let mut binary: Vec<_> = Op::ALL.map(Op::mark).into();
    binary.extend(Comparison::MARKS.map(Comparison::mark));
    let words = [Comparison::In, Comparison::NotIn, Comparison::Is, Comparison::IsNot];
    binary.extend(words.map(Comparison::mark));
    binary.extend(["and", "or"]);

    for left in TYPES {
        for sign in Unary::ALL.map(Unary::mark).into_iter().chain(["not"]) {
            probe(
                rows,
                format!("unary:{sign} {left}"),
                &format!("a:{left}"),
                &format!("z = {sign} a"),
            );
        }

        for right in TYPES.into_iter().chain(["None"]) {
            let (params, value) = if right == "None" {
                (format!("a:{left}"), "None")
            } else {
                (format!("a:{left}, b:{right}"), "b")
            };

            for sign in &binary {
                let key = format!("binary:{left} {sign} {right}");
                probe(rows, key, &params, &format!("z = a {sign} {value}"));
            }

            for sign in Op::ALL.map(Op::update_mark) {
                let key = format!("update:{left} {sign} {right}");
                probe(rows, key, &params, &format!("z = a\n    z {sign} {value}"));
            }
        }
    }
}

/// One row per distinct AST shape. Vary signs, magnitudes and zero in the input data,
/// not in this count. Tuple bounds need literals; the other types can have variable bounds.
fn slices(rows: &mut BTreeSet<String>) {
    for ty in TYPES {
        let params = format!("a:{ty}, i:int");
        for index in ["[0]", "[i]"] {
            probe(rows, format!("index:{ty}{index}"), &params, &format!("z = a{index}"));
        }

        let tuple = ty.starts_with("tuple");
        for start in ["", if tuple { "0" } else { "i" }] {
            for end in ["", if tuple { "1" } else { "i" }] {
                for step in ["", if tuple { ":2" } else { ":i" }] {
                    let part = format!("[{start}:{end}{step}]");
                    let body = format!("z = a{part}");
                    probe(rows, format!("slice:{ty}{part}"), &params, &body);

                    let store = format!("b = a\n    b{part} = [1]");
                    let del = format!("b = a\n    del b{part}");
                    probe(rows, format!("write:{ty}{part}"), &params, &store);
                    probe(rows, format!("delete:{ty}{part}"), &params, &del);
                }
            }
        }
    }
}

/// Iteration, comprehension forms and the visible start, stop and step arguments.
fn walks(rows: &mut BTreeSet<String>) {
    for ty in TYPES {
        let params = format!("a:{ty}");
        probe(rows, format!("iterate:{ty}"), &params, "for x in a:\n        pass");
        probe(rows, format!("unpack:{ty}"), &params, "x, y = a");
        probe(rows, format!("star:{ty}"), &params, "x, *y = a");
    }

    for args in ["n", "i, n", "i, n, 1", "i, n, -1", "i, n, 2", "i, n, -2", "i, n, k"] {
        let body = format!("for x in range({args}):\n        pass");
        probe(rows, format!("range:{args}"), "i:int, n:int, k:int", &body);
    }

    let kinds = [
        ("single", ""),
        ("filter", " if x"),
        ("nested", " for y in a"),
        ("filtered-nested", " if x for y in a if y"),
    ];

    for (name, begin, end) in [
        ("list", "[x", "]"),
        ("dict", "{x:x", "}"),
        ("set", "{x", "}"),
        ("generator", "sum(x", ")"),
    ] {
        for (kind, clause) in kinds {
            let body = format!("z = {begin} for x in a{clause}{end}");
            probe(rows, format!("comprehension:{name}.{kind}"), "a:list[int]", &body);
        }
    }
}

/// Constants, optionals and class functions outside the ordinary method tables.
fn values(rows: &mut BTreeSet<String>) {
    for ty in TYPES {
        let text = format!("def probe(a:{ty} | None):\n    z = a is None\n");
        if !ty.contains("None") && accepted(&text) {
            rows.insert(format!("optional:{ty}"));
        }
    }

    for (name, literal) in
        [("list", "[1, 2]"), ("dict", "{1: 2}"), ("set", "{1, 2}"), ("tuple", "(1, 2)")]
    {
        if accepted(&format!("VALUES = {literal}\n\ndef probe():\n    z = VALUES\n")) {
            rows.insert(format!("constant:{name}"));
        }
    }
    probe(rows, "method:dict.fromkeys".to_owned(), "a:list[int]", "z = dict.fromkeys(a, 0)");
}

/// Arguments in each call are crossed independently over int and float in test_calculations.
fn arguments(rows: &mut BTreeSet<String>) {
    let mut add = |call: String| assert!(rows.insert(format!("arguments:{call}")));
    for name in ["min", "max"] {
        add(format!("{name}(a,b)"));
        add(format!("{name}(a,b,c)"));
        add(format!("{name}(xs,default=b)"));
    }
    for name in ["get", "setdefault", "pop"] {
        add(format!("d.{name}(key,b)"));
    }

    for name in ["atan2", "copysign", "hypot", "pow", "log", "gcd", "lcm", "isclose"] {
        add(format!("math.{name}(a,b)"));
    }
    for keyword in ["rel_tol", "abs_tol"] {
        add(format!("math.isclose(a,b,{keyword}=c)"));
    }

    let totals = ["sum(xs,b)", "sum(xs,start=b)"];
    let numbers = ["pow(a,b)", "pow(a,b,c)", "divmod(a,b)", "round(a,b)"];
    let walks = ["list(range(a,b))", "list(range(a,b,c))", "list(enumerate(xs,b))"];
    for call in totals.into_iter().chain(numbers).chain(walks) {
        add(call.to_owned());
    }
}

/// Every key occurs once. A row groups keys with the same family and verdict.
fn decisions() -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for line in TABLE.lines() {
        let mut cells = line.split('\t');
        let family = cells.next().unwrap();
        assert!(matches!(cells.next(), Some("same" | "stop" | "different")), "{line}");
        for key in cells {
            assert!(all.insert(format!("{family}:{key}")), "{key}");
        }
    }
    all
}

/// Every operation accepted by the checker needs a measured verdict.
#[test]
fn python_operations() {
    let mut rows = names();
    operators(&mut rows);
    slices(&mut rows);
    walks(&mut rows);
    values(&mut rows);
    arguments(&mut rows);
    for key in ["Lambda.loop_capture", "JoinedStr", "Try", "Raise", "BinOp.Pow.neg_exp"] {
        rows.insert(format!("syntax:{key}"));
    }

    let listed = decisions();
    assert!(
        rows == listed,
        "missing: {:?}, obsolete: {:?}",
        rows.difference(&listed),
        listed.difference(&rows)
    );
}
