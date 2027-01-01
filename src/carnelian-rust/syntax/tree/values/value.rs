//! Any value.

use crate::source::Span;
use crate::syntax::tree::{Comparison, Logic, Name, Op, Rescue, Unary};

/// A value, and where it stands.
#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// The name, if the value is nothing but one.
    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            ExprKind::Name(name) => Some(name),
            _ => None,
        }
    }

    /// Whether this is `super()`.
    pub fn is_super(&self) -> bool {
        match &self.kind {
            ExprKind::Call { callee, args } => args.is_empty() && callee.name() == Some("super"),
            _ => false,
        }
    }
}

/// How a value is written.
#[derive(Clone, Debug)]
pub enum ExprKind {
    /// The digits of a whole number.
    Int(String),
    /// A number with a point or an exponent, as it was written.
    Float(String),
    Text(String),
    /// `b"..."`
    Bytes(Vec<u8>),
    Bool(bool),
    None,
    Name(String),
    /// `(name := value)` at the beginning of a condition.
    Bind {
        name: Name,
        value: Box<Expr>,
    },
    Await(Box<Expr>),
    Unary(Unary, Box<Expr>),
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Not(Box<Expr>),
    /// `left and right`, `left or right`
    Logic {
        op: Logic,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `first < second < third`
    Compare {
        first: Box<Expr>,
        rest: Vec<(Comparison, Expr)>,
    },
    /// `of is None`, or `of is not None`
    IsNone {
        of: Box<Expr>,
        is_not: bool,
    },
    /// `yes if condition else no`
    Choice {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// `value or raise`, `value or stop`
    Rescue {
        value: Box<Expr>,
        how: Rescue,
    },
    /// A `*values` or `**names` argument of a call.
    Unpacked {
        dict: bool,
        value: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    /// `of.name`
    Attribute {
        of: Box<Expr>,
        name: Name,
    },
    /// `of[at]`
    Index {
        of: Box<Expr>,
        at: Box<Expr>,
    },
    /// `of[from:to]` or `of[from:to:step]`
    Slice {
        of: Box<Expr>,
        from: Option<Box<Expr>>,
        to: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
    },
    List(Vec<Expr>),
    /// A list or dict whose parts are single entries or whole collections marked with stars.
    Expanded {
        dict: bool,
        parts: Vec<(bool, Expr)>,
    },
    /// `(a, b)`
    Tuple(Vec<Expr>),
    /// `{a, b}`
    Set(Vec<Expr>),
    /// `{element for target in source}`
    SetComprehension(Box<Comprehension>),
    /// `{key: value}`
    Dict(Vec<(Expr, Expr)>),
    Comprehension(Box<Comprehension>),
    DictComprehension(Box<DictComprehension>),
    /// `element for target in source`, as the only argument of a call
    Generator(Box<Comprehension>),
    /// `f"..."`
    Format(Vec<FormatPart>),
    /// `t"..."`
    Template(Vec<FormatPart>),
    Lambda(Box<Lambda>),
}

/// A value in a call, which may say what it is for.
#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<Name>,
    pub value: Expr,
}

/// `[element for target in source if condition]`
#[derive(Clone, Debug)]
pub struct Comprehension {
    pub together: bool,
    pub element: Expr,
    pub each: Each,
}

/// `{key: value for target in source if condition}`
#[derive(Clone, Debug)]
pub struct DictComprehension {
    pub key: Expr,
    pub value: Expr,
    pub each: Each,
}

/// `for target in source if condition`
#[derive(Clone, Debug)]
pub struct Each {
    pub target: Pattern,
    pub source: Expr,
    pub conditions: Vec<Expr>,
    pub next: Option<Box<Each>>,
}

/// The target behind `for`, including in a comprehension.
pub type Pattern = crate::syntax::tree::Target;

/// A piece of `f"..."`.
#[derive(Clone, Debug)]
pub enum FormatPart {
    Text(String),
    /// `{value:spec}`
    Value {
        value: Expr,
        debug: Option<String>,
        conversion: Option<char>,
        spec: Option<String>,
        /// Width and precision expressions, in order of appearance.
        sizes: Vec<Expr>,
    },
}

/// `lambda params: value`
#[derive(Clone, Debug)]
pub struct Lambda {
    pub params: Vec<crate::syntax::tree::Param>,
    pub value: Expr,
}

impl Lambda {
    /// A direct item binding needs no collection or default evaluation.
    pub fn item_name(&self) -> Option<&Name> {
        let [one] = self.params.as_slice() else { return None };
        let plain = one.passing == crate::syntax::tree::Passing::Either && one.default.is_none();
        plain.then_some(&one.name)
    }

    /// Parameter defaults in declaration order, then the body.
    pub fn expressions(&self) -> Vec<&Expr> {
        let defaults = self.params.iter().filter_map(|p| p.default.as_ref());
        defaults.chain(std::iter::once(&self.value)).collect()
    }
}
