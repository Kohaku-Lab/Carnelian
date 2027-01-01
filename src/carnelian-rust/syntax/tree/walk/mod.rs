//! Going through what was written, reading or mutating every node.

mod expr;
mod mutate;

use crate::source::Span;
use crate::syntax::tree::{
    Each, Expr, ExprKind, FormatPart, Name, Pattern, Rescue, Stmt, StmtKind,
};

pub use expr::{visit_case, visit_expr, visit_pattern};
pub use mutate::{visit_class, visit_function, visit_stmt, visit_type, VisitMut};

impl Expr {
    /// The values right inside this one.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Bool(_)
            | ExprKind::None
            | ExprKind::Name(_) => vec![],

            ExprKind::Bind { name: _, value } | ExprKind::Unpacked { dict: _, value } => {
                vec![value]
            }
            ExprKind::Await(inner) | ExprKind::Unary(_, inner) | ExprKind::Not(inner) => {
                vec![inner]
            }

            ExprKind::Attribute { of, .. } => vec![of],

            ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
                vec![left, right]
            }
            ExprKind::Compare { first, rest } => {
                std::iter::once(&**first).chain(rest.iter().map(|(_, one)| one)).collect()
            }

            ExprKind::Choice { condition, yes, no } => vec![condition, yes, no],
            ExprKind::Rescue { value, how } => match how {
                Rescue::Other(error) | Rescue::Fallback(Some(error)) => vec![value, error],
                Rescue::Pass | Rescue::Stop | Rescue::Fallback(None) => vec![value],
            },
            ExprKind::Call { callee, args } => {
                std::iter::once(&**callee).chain(args.iter().map(|arg| &arg.value)).collect()
            }
            ExprKind::Lambda(one) => one.expressions(),

            ExprKind::Index { .. }
            | ExprKind::Slice { .. }
            | ExprKind::List(_)
            | ExprKind::Tuple(_)
            | ExprKind::Set(_)
            | ExprKind::Expanded { .. } => self.children_of_lists(),

            ExprKind::Dict(_)
            | ExprKind::Comprehension(_)
            | ExprKind::Generator(_)
            | ExprKind::SetComprehension(_)
            | ExprKind::DictComprehension(_)
            | ExprKind::Template(_)
            | ExprKind::Format(_) => self.children_of_lists(),
        }
    }

    /// The values right inside a list, a dict or a part of one.
    fn children_of_lists(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Index { of, at } => vec![of, at],
            ExprKind::Slice { of, from, to, step } => {
                let ends = from.iter().chain(to).chain(step).map(|end| &**end);
                std::iter::once(&**of).chain(ends).collect()
            }

            ExprKind::List(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
                items.iter().collect()
            }
            ExprKind::Expanded { dict: _, parts } => parts.iter().map(|(_, part)| part).collect(),
            ExprKind::Dict(entries) => entries.iter().flat_map(|(key, one)| [key, one]).collect(),

            ExprKind::Comprehension(one)
            | ExprKind::Generator(one)
            | ExprKind::SetComprehension(one) => {
                one.each.values().into_iter().chain([&one.element]).collect()
            }
            ExprKind::DictComprehension(one) => {
                one.each.values().into_iter().chain([&one.key, &one.value]).collect()
            }

            ExprKind::Format(parts) | ExprKind::Template(parts) => {
                parts.iter().flat_map(FormatPart::values).collect()
            }
            _ => unreachable!("non-collection handled in children"),
        }
    }

    /// The values in a tuple and in the tuples in it, or this value itself.
    pub fn leaves(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Tuple(parts) => parts.iter().flat_map(Expr::leaves).collect(),
            _ => vec![self],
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
    pub fn values(&self) -> Vec<&Expr> {
        std::iter::successors(Some(self), |each| each.next.as_deref())
            .flat_map(|each| std::iter::once(&each.source).chain(&each.conditions))
            .collect()
    }
}

impl FormatPart {
    /// A hole and its width and precision, in evaluation order.
    fn values(&self) -> impl Iterator<Item = &Expr> {
        let (one, sizes) = match self {
            FormatPart::Text(_) => (None, &[][..]),
            FormatPart::Value { value, sizes, .. } => (Some(value), sizes.as_slice()),
        };
        one.into_iter().chain(sizes)
    }
}

impl Stmt {
    /// The values right in this line, without those in its blocks.
    pub fn values(&self) -> Vec<&Expr> {
        match &self.kind {
            StmtKind::Declare { .. } => vec![],
            StmtKind::Pass | StmtKind::Break | StmtKind::Continue | StmtKind::Rust(_) => vec![],
            StmtKind::Return(value) => value.iter().collect(),
            StmtKind::Yield(value) => vec![value],
            StmtKind::Raise { error, cause } => error.iter().chain(cause).collect(),
            StmtKind::Assign { value, .. } | StmtKind::Value(value) | StmtKind::Delete(value) => {
                vec![value]
            }
            StmtKind::Put { place, value } | StmtKind::Update { place, value, .. } => {
                vec![place, value]
            }

            StmtKind::Unpack { target, rest: _, value } => {
                let is_name = |one: &&Expr| matches!(one.kind, ExprKind::Name(_));
                let places = target.leaves().into_iter().filter(|one| !is_name(one));
                places.chain([value]).collect()
            }
            StmtKind::Chain { targets, value } => {
                std::iter::once(value).chain(targets.iter().flat_map(Pattern::places)).collect()
            }

            StmtKind::With { items, .. } => items
                .iter()
                .flat_map(|item| {
                    std::iter::once(&item.value).chain(item.target.iter().flat_map(Pattern::places))
                })
                .collect(),
            StmtKind::Assert { condition, message } => {
                std::iter::once(condition).chain(message).collect()
            }

            StmtKind::If { branches, .. } => branches.iter().map(|(one, _)| one).collect(),
            StmtKind::While { condition, .. } => vec![condition],
            StmtKind::For { target, source, .. } => {
                std::iter::once(source).chain(target.places()).collect()
            }
            StmtKind::Match { subject, arms, .. } => {
                let guards = arms.iter().filter_map(|arm| arm.guard.as_ref());
                std::iter::once(subject).chain(guards).collect()
            }
            StmtKind::Try { .. } | StmtKind::Together(_) | StmtKind::Function(_) => vec![],
        }
    }

    /// The blocks below this line.
    pub fn blocks(&self) -> Vec<&[Stmt]> {
        match &self.kind {
            StmtKind::If { branches, otherwise } => {
                let bodies = branches.iter().map(|(_, body)| body.as_slice());
                bodies.chain([otherwise.as_slice()]).collect()
            }
            StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::Together(body)
            | StmtKind::With { body, .. } => vec![body],

            StmtKind::Match { arms, .. } => arms.iter().map(|arm| arm.body.as_slice()).collect(),
            StmtKind::Try { body, handlers, otherwise, finally } => {
                let caught = handlers.iter().map(|one| one.body.as_slice());
                std::iter::once(body.as_slice())
                    .chain(caught)
                    .chain([otherwise.as_slice(), finally.as_slice()])
                    .collect()
            }

            StmtKind::Pass
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Return(_)
            | StmtKind::Yield(_) => vec![],
            StmtKind::Declare { .. } => vec![],

            StmtKind::Raise { .. } | StmtKind::Assign { .. } | StmtKind::Put { .. } => vec![],
            StmtKind::Chain { .. }
            | StmtKind::Unpack { .. }
            | StmtKind::Update { .. }
            | StmtKind::Delete(_) => vec![],

            StmtKind::Assert { .. }
            | StmtKind::Function(_)
            | StmtKind::Value(_)
            | StmtKind::Rust(_) => vec![],
        }
    }

    /// The blocks below this line, for changing them.
    pub fn blocks_mut(&mut self) -> Vec<&mut Vec<Stmt>> {
        match &mut self.kind {
            StmtKind::If { branches, otherwise } => {
                let bodies = branches.iter_mut().map(|(_, body)| body);
                bodies.chain([otherwise]).collect()
            }
            StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::Together(body)
            | StmtKind::With { body, .. } => vec![body],

            StmtKind::Match { arms, .. } => arms.iter_mut().map(|arm| &mut arm.body).collect(),
            StmtKind::Try { body, handlers, otherwise, finally } => {
                let caught = handlers.iter_mut().map(|one| &mut one.body);
                std::iter::once(body).chain(caught).chain([otherwise, finally]).collect()
            }

            StmtKind::Pass
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Return(_)
            | StmtKind::Yield(_) => vec![],
            StmtKind::Declare { .. } => vec![],

            StmtKind::Raise { .. } | StmtKind::Assign { .. } | StmtKind::Put { .. } => vec![],
            StmtKind::Chain { .. }
            | StmtKind::Unpack { .. }
            | StmtKind::Update { .. }
            | StmtKind::Delete(_) => vec![],

            StmtKind::Assert { .. }
            | StmtKind::Function(_)
            | StmtKind::Value(_)
            | StmtKind::Rust(_) => vec![],
        }
    }
}

impl Pattern {
    /// Every name in it.
    pub fn names(&self) -> Vec<&Name> {
        match self {
            Pattern::Name(name) => vec![name],
            Pattern::Place(_) => vec![],
            Pattern::Rest(inner) => inner.names(),
            Pattern::Several(parts) => parts.iter().flat_map(Pattern::names).collect(),
        }
    }

    /// Where it stands, from its first name to its last.
    pub fn span(&self) -> Span {
        match self {
            Pattern::Name(name) => name.span,
            Pattern::Place(place) => place.span,
            Pattern::Rest(inner) => inner.span(),
            Pattern::Several(parts) => match parts.as_slice() {
                [first, .., last] => first.span().to(last.span()),
                [only] => only.span(),
                [] => Span::default(),
            },
        }
    }
}
