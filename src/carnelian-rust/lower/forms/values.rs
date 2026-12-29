//! Values.

use crate::lower::forms::{Helper, Sign, Stmt};
use crate::program::Comparison;

/// Where a runtime stop points: a line in the current file, or a file and line from another.
#[derive(Clone, Debug)]
pub enum LineAt {
    Same(usize),
    From(String, usize),
}

/// A value.
#[derive(Clone, Debug)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    /// `b"..."`
    Bytes(Vec<u8>),
    Name(String),
    /// Where a stop message points, or nothing when nobody keeps the `.crn` file.
    Line(Option<LineAt>),
    /// `()`
    Unit,
    /// `Vec::new()`
    NoItems,
    /// `Vec::<ty>::new()`, `ty` being the type of an item
    NoItemsOf(String),
    /// `vec![items]`
    Items(Vec<Expr>),
    /// `[items]`
    Array(Vec<Expr>),
    /// `Dict::new()`
    NoEntries,
    /// `Dict::<types>::new()`, `types` being those of a key and a value
    NoEntriesOf(String),
    /// `Dict::from([(key, value)])`
    Entries(Vec<(Expr, Expr)>),
    /// `Set::new()`
    NoMembers,
    /// `Set::<ty>::new()`, `ty` being the type of what it holds
    NoMembersOf(String),
    /// `Set::from([items])`
    Members(Vec<Expr>),
    /// `(a, b)`
    Tuple(Vec<Expr>),
    /// `name { field: value }`, or `name` without fields
    Record {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    /// `from..to`, without an end if there is none
    Range {
        from: Box<Expr>,
        to: Option<Box<Expr>>,
    },
    /// `format!(template, args)`, or `println!`
    Format {
        prints: bool,
        template: String,
        args: Vec<Expr>,
    },
    /// `&value`
    Borrow(Box<Expr>),
    /// `&mut value`
    BorrowMut(Box<Expr>),
    /// `*value`
    Deref(Box<Expr>),
    /// `!value`
    Not(Box<Expr>),
    /// `let Some(name) = value`, where a condition stands
    IsSome {
        name: String,
        value: Box<Expr>,
    },
    /// `let pattern = value`, where a condition stands
    IsLet {
        pattern: String,
        value: Box<Expr>,
    },
    /// `matches!(value, pattern)`
    Matches {
        value: Box<Expr>,
        pattern: String,
    },
    /// The value of a union after a type test.
    Payload {
        value: Box<Expr>,
        variant: String,
    },
    /// `value.await`
    Await(Box<Expr>),
    /// `value?`
    Try(Box<Expr>),
    /// `return value`, where a value would stand
    Return(Box<Expr>),
    /// `break 'label value`
    Leave {
        label: String,
        value: Option<Box<Expr>>,
    },
    /// `'label: { body end }`
    Labelled {
        label: String,
        body: Vec<Stmt>,
        end: Option<Box<Expr>>,
    },
    /// `match value { Ok(value) => value, Err(pattern) => leaves }`, with one or more ways to leave
    OrLeave {
        value: Box<Expr>,
        /// Whether there is a value when it does not fail.
        gives: bool,
        ways: Vec<(String, Expr)>,
    },
    /// `assert!(condition, template, args)`
    Assert {
        condition: Box<Expr>,
        template: String,
        args: Vec<Expr>,
    },
    /// `-value`
    Negate(Box<Expr>),
    /// `value as ty`
    Cast {
        value: Box<Expr>,
        ty: &'static str,
    },
    /// `left sign right`
    Binary {
        sign: Sign,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `function(args)`
    Call {
        function: String,
        args: Vec<Expr>,
    },
    /// `(function)(args)` where the function is an expression.
    Invoke {
        function: Box<Expr>,
        args: Vec<Expr>,
    },
    /// A closure that owns its captures, optionally shared in an Arc.
    Stored {
        function: Box<Expr>,
        ty: Option<String>,
    },
    /// A call of a helper.
    Help {
        helper: Helper,
        args: Vec<Expr>,
    },
    /// The same for a helper that gives a value of the type `ty`.
    HelpAs {
        helper: Helper,
        ty: String,
        args: Vec<Expr>,
    },
    /// `on.name(args)`
    Method {
        on: Box<Expr>,
        name: String,
        args: Vec<Expr>,
    },
    /// `of.name`
    Field {
        of: Box<Expr>,
        name: String,
    },
    /// `|params| -> gives { body }`
    Function {
        params: Vec<String>,
        gives: Option<String>,
        body: Vec<Stmt>,
    },
    /// `value as ty`, for a type of the program
    As {
        value: Box<Expr>,
        ty: String,
    },
    /// `|params| value`
    Closure {
        params: Vec<String>,
        value: Box<Expr>,
    },
    /// `if condition { yes } else { no }`
    Choose {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// `{ body value }`
    Block {
        body: Vec<Stmt>,
        value: Box<Expr>,
    },
}

impl Expr {
    /// Awaits the call while all temporary arguments are still in scope.
    pub fn awaited(self) -> Expr {
        match self {
            Expr::Block { body, value } => Expr::Block { body, value: Box::new(value.awaited()) },
            value => Expr::Await(Box::new(value)),
        }
    }

    /// Whether this is the variable or the field `place`.
    pub fn is_the_place(&self, place: &Expr) -> bool {
        match (self, place) {
            (Expr::Name(one), Expr::Name(other)) => one == other,
            (Expr::Deref(one), Expr::Deref(other)) => one.is_the_place(other),
            (Expr::Field { of: one, name }, Expr::Field { of: other, name: same }) => {
                name == same && one.is_the_place(other)
            }
            _ => false,
        }
    }

    /// `&self`.
    pub fn borrow(self) -> Expr {
        Expr::Borrow(Box::new(self))
    }

    /// The same as a slice: `&[items]` in place of `&vec![items]`.
    pub fn as_slice(self) -> Expr {
        match self {
            Expr::Borrow(inner) => match *inner {
                Expr::Items(items) => Expr::Array(items).borrow(),
                other => other.borrow(),
            },
            other => other,
        }
    }

    /// `self.to_owned()`, or `String::new()` for `""`.
    pub fn to_text(self) -> Expr {
        match self {
            Expr::Text(text) if text.is_empty() => {
                Expr::Call { function: "String::new".to_owned(), args: vec![] }
            }
            text => text.method("to_owned", vec![]),
        }
    }

    /// `left sign right`.
    pub fn binary(left: Expr, sign: Sign, right: Expr) -> Expr {
        Expr::Binary { sign, left: Box::new(left), right: Box::new(right) }
    }

    /// The name of something.
    pub fn name(name: &str) -> Expr {
        Expr::Name(name.to_owned())
    }

    /// `*self`.
    pub fn deref(self) -> Expr {
        Expr::Deref(Box::new(self))
    }

    /// `self as ty`.
    pub fn cast(self, ty: &'static str) -> Expr {
        Expr::Cast { value: Box::new(self), ty }
    }

    /// `function(arg)`.
    pub fn call(function: &str, arg: Expr) -> Expr {
        Expr::Call { function: function.to_owned(), args: vec![arg] }
    }

    /// Whether it is a name or a field of one, which costs nothing to find.
    pub fn is_simple(&self) -> bool {
        match self {
            Expr::Name(_) => true,
            Expr::Field { of, .. } => of.is_simple(),
            _ => false,
        }
    }

    /// `!self`, in the shortest way to say it.
    pub fn turned(self) -> Expr {
        match self {
            Expr::Not(inner) => *inner,
            Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right } => {
                Expr::Binary { sign: Sign::Comparison(Comparison::Differs), left, right }
            }
            Expr::Binary { sign: Sign::Comparison(Comparison::Differs), left, right } => {
                Expr::Binary { sign: Sign::Comparison(Comparison::Equal), left, right }
            }
            other => Expr::Not(Box::new(other)),
        }
    }

    /// `self.name(args)`.
    pub fn method(self, name: &str, args: Vec<Expr>) -> Expr {
        Expr::Method { on: Box::new(self), name: name.to_owned(), args }
    }
}
