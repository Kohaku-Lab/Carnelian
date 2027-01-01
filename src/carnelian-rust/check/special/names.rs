//! Which of these methods there are, and how each is written.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Mode, Param, Passing};
use crate::syntax::tree::{Function, Name, Op};
use crate::types::Type;

/// How such a method is written, and what it is called in Rust.
struct Row {
    name: &'static str,
    /// The first line. `T` stands for any type, and `Self` for the class.
    head: &'static str,
    rust: &'static str,
}

/// All of them.
const TABLE: [Row; 29] = [
    row("__str__", "def __str__(self) -> str:", "text"),
    row("__int__", "def __int__(self) -> int:", "integer"),
    row("__float__", "def __float__(self) -> float:", "floating"),
    row("__abs__", "def __abs__(self) -> T:", "absolute"),
    row("__repr__", "def __repr__(self) -> str:", "repr"),
    row("__eq__", "def __eq__(self, other: Self) -> bool:", "equals"),
    row("__hash__", "def __hash__(self) -> int:", "hashed"),
    row("__lt__", "def __lt__(self, other: Self) -> bool:", "is_less"),
    row("__le__", "def __le__(self, other: Self) -> bool:", "is_at_most"),
    row("__len__", "def __len__(self) -> int:", "len"),
    row("__bool__", "def __bool__(self) -> bool:", "is_true"),
    row("__contains__", "def __contains__(self, item: T) -> bool:", "contains"),
    row("__getitem__", "def __getitem__(self, at: T) -> T:", "item"),
    row("__setitem__", "def __setitem__(mutable self, at: T, value: T):", "set_item"),
    row("__call__", "def __call__(self, ...) -> T:", "call"),
    row("__iter__", "def __iter__(self) -> list[T]:", "items"),
    row("__enter__", "def __enter__(mutable self) -> T:", "enter"),
    row("__exit__", "def __exit__(mutable self):", "exit"),
    row("__neg__", "def __neg__(self) -> T:", "negated"),
    row("__pos__", "def __pos__(self) -> T:", "positive"),
    row("__invert__", "def __invert__(self) -> T:", "inverted"),
    row("__add__", "def __add__(self, other: T) -> T:", "plus"),
    row("__sub__", "def __sub__(self, other: T) -> T:", "minus"),
    row("__mul__", "def __mul__(self, other: T) -> T:", "times"),
    row("__truediv__", "def __truediv__(self, other: T) -> T:", "divided"),
    row("__floordiv__", "def __floordiv__(self, other: T) -> T:", "floor_divided"),
    row("__mod__", "def __mod__(self, other: T) -> T:", "remainder"),
    row("__pow__", "def __pow__(self, other: T) -> T:", "power"),
    row("__init__", "def __init__(self, ...):", "new"),
];

/// The operators with the methods that do them.
pub const BOTH: [(Op, &str); 7] = [
    (Op::Add, "__add__"),
    (Op::Subtract, "__sub__"),
    (Op::Multiply, "__mul__"),
    (Op::Divide, "__truediv__"),
    (Op::FloorDivide, "__floordiv__"),
    (Op::Remainder, "__mod__"),
    (Op::Power, "__pow__"),
];

/// A row of the table.
const fn row(name: &'static str, head: &'static str, rust: &'static str) -> Row {
    Row { name, head, rust }
}

/// The name of such a method in Rust, or the name itself for every other one.
pub fn rust_name(name: &str) -> &str {
    TABLE.iter().find(|row| row.name == name).map_or(name, |row| row.rust)
}

impl Checker {
    /// Check a special method's signature and whether either name would shadow the other in Rust.
    pub fn is_special(&mut self, of: &Name, method: &Function, head: &Head) {
        let name = &method.name;
        let Some(row) = TABLE.iter().find(|row| row.name == name.text || row.rust == name.text)
        else {
            if !name.text.starts_with("__") {
                return;
            }
            let known = TABLE.iter().map(|row| row.name);
            let message = format!("`{}` has no special meaning", name.text);
            return self.unknown(name.span, message, &name.text, known);
        };

        let special = name.text == row.name;
        let other = if special { row.rust } else { row.name };
        if self.methods.contains_key(&(of.text.clone(), other.to_owned())) {
            let message = format!("`{}` and `{}` have the same name in Rust", row.name, row.rust);
            let span = if method.is_copy { of.span } else { name.span };
            let wrong = Diagnostic::new(Kind::Name, span, message);
            let label = format!("rename `{}`", row.rust);
            self.found.push(wrong.or(label, format!("my_{}", row.rust)));
        }

        if name.text == "__exit__" {
            return self.exit_signature(method, head);
        }
        let is_own = |name: &str| self.is_kind_of(&of.text, name);
        if special && !is_written_like(row, is_own, head, method.gives_itself, self.numbers) {
            let message = format!("the language calls `{}`, and in another way", name.text);
            let write = row.head.replace("Self", &of.text);
            self.wrong_type(name.span, message, "how it is written", write);
        }
    }
}

/// Whether a method takes and gives what the first line in the table says. `is_own` holds for its class and those
/// above it. What one gives that `gives_itself` was taken out of its head.
fn is_written_like(
    row: &Row,
    is_own: impl Fn(&str) -> bool,
    head: &Head,
    gives_itself: bool,
    numbers: crate::types::Numbers,
) -> bool {
    let is_free = row.head.contains("...");
    if is_free {
        return true;
    }

    let gives = row.head.rsplit("-> ").next().unwrap_or_default().trim_end_matches(':');
    let is_given = match gives {
        _ if gives_itself => true,
        "str" => head.gives == Type::Str,
        "int" if row.name == "__len__" => head.gives == numbers.integer(),
        "int" => head.gives == Type::Int,
        "float" => head.gives == Type::Float,
        "bool" => head.gives == Type::Bool,
        "list[T]" => matches!(head.gives, Type::List(_)),
        "T" => head.gives != Type::None,
        _ => head.gives == Type::None,
    };

    let is_same =
        |one: &Param| one.ty.key().is_some_and(&is_own) || matches!(one.ty, Type::Param(_));
    let is_other = !row.head.contains("other: Self") || head.params.first().is_some_and(is_same);
    let is_simple = |one: &Param| {
        one.mode == Mode::Read && one.default.is_none() && one.passing == Passing::Either
    };
    let may_change = row.head.contains("mutable self") || head.receiver != Some(Mode::Mutable);

    let takes = row.head.matches(", ").count();
    let takes_that = takes == head.params.len() && head.params.iter().all(is_simple);
    takes_that && may_change && is_given && is_other
}
