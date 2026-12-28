//! Going through what was written.

use crate::source::Span;
use crate::syntax::tree::{
    Each, Expr, ExprKind, FormatPart, Name, Pattern, Rescue, Stmt, StmtKind,
};

impl Expr {
    /// The values right inside this one.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Negate(inner) | ExprKind::Not(inner) => vec![inner],
            ExprKind::Attribute { of, .. } | ExprKind::IsNone { of, .. } => vec![of],
            ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
                vec![left, right]
            }
            ExprKind::Compare { first, rest } => {
                std::iter::once(&**first).chain(rest.iter().map(|(_, one)| one)).collect()
            }

            ExprKind::Choice { condition, yes, no } => vec![condition, yes, no],
            ExprKind::Rescue { value, how: Rescue::Other(error) } => vec![value, error],
            ExprKind::Rescue { value, .. } => vec![value],
            ExprKind::Call { callee, args } => {
                std::iter::once(&**callee).chain(args.iter().map(|arg| &arg.value)).collect()
            }
            ExprKind::Lambda(one) => vec![&one.value],

            _ => self.children_of_lists(),
        }
    }

    /// The values right inside a list, a dict or a part of one.
    fn children_of_lists(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Index { of, at } => vec![of, at],
            ExprKind::Slice { of, from, to } => {
                let ends = from.iter().chain(to).map(|end| &**end);
                std::iter::once(&**of).chain(ends).collect()
            }

            ExprKind::List(items) => items.iter().collect(),
            ExprKind::Dict(entries) => entries.iter().flat_map(|(key, one)| [key, one]).collect(),
            ExprKind::Comprehension(one) | ExprKind::Generator(one) => {
                one.each.values().into_iter().chain([&one.element]).collect()
            }
            ExprKind::DictComprehension(one) => {
                one.each.values().into_iter().chain([&one.key, &one.value]).collect()
            }

            ExprKind::Format(parts) => parts.iter().filter_map(FormatPart::value).collect(),
            _ => vec![],
        }
    }

    /// Calls `see` with this value and with every one in it.
    pub fn walk<'a>(&'a self, see: &mut impl FnMut(&'a Expr)) {
        see(self);
        for child in self.children() {
            child.walk(see);
        }
    }
}

impl Each {
    /// The values in it.
    fn values(&self) -> Vec<&Expr> {
        std::iter::once(&self.source).chain(&self.conditions).collect()
    }
}

impl FormatPart {
    /// The value in it, if it is no text.
    fn value(&self) -> Option<&Expr> {
        match self {
            FormatPart::Text(_) => None,
            FormatPart::Value { value, .. } => Some(value),
        }
    }
}

impl Stmt {
    /// The values right in this line, without those in its blocks.
    pub fn values(&self) -> Vec<&Expr> {
        match &self.kind {
            StmtKind::Return(Some(value)) | StmtKind::Raise(value) => vec![value],
            StmtKind::Assign { value, .. } | StmtKind::Value(value) => vec![value],
            StmtKind::Put { place, value } | StmtKind::Update { place, value, .. } => {
                vec![place, value]
            }
            StmtKind::Delete(place) => vec![place],

            StmtKind::If { branches, .. } => branches.iter().map(|(one, _)| one).collect(),
            StmtKind::While { condition, .. } => vec![condition],
            StmtKind::For { source, .. } => vec![source],
            _ => vec![],
        }
    }

    /// The blocks below this line.
    pub fn blocks(&self) -> Vec<&[Stmt]> {
        match &self.kind {
            StmtKind::If { branches, otherwise } => {
                let bodies = branches.iter().map(|(_, body)| body.as_slice());
                bodies.chain([otherwise.as_slice()]).collect()
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => vec![body],
            _ => vec![],
        }
    }
}

impl Pattern {
    /// Every name in it.
    pub fn names(&self) -> Vec<&Name> {
        match self {
            Pattern::Name(name) => vec![name],
            Pattern::Several(parts) => parts.iter().flat_map(Pattern::names).collect(),
        }
    }

    /// Where it stands, from its first name to its last.
    pub fn span(&self) -> Span {
        match self.names()[..] {
            [first, .., last] => first.span.to(last.span),
            [only] => only.span,
            [] => Span::default(),
        }
    }
}
