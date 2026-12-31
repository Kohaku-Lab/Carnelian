//! What is inside of values, for those who go through them.

use crate::form::rust::{Expr, Stmt, StmtKind};

impl Expr {
    /// The values right inside of this one, in the order in which they are worked out, each of them once. There
    /// is none where some may be left out, or where lines stand in between.
    pub fn parts(&self) -> Option<Vec<&Expr>> {
        Some(match self {
            Expr::Items(all) | Expr::Array(all) | Expr::Members(all) | Expr::Tuple(all) => {
                all.iter().collect()
            }
            Expr::Call { args, .. }
            | Expr::Help { args, .. }
            | Expr::HelpAs { args, .. }
            | Expr::Format { args, .. } => args.iter().collect(),

            Expr::Entries(all) => all.iter().flat_map(|(key, value)| [key, value]).collect(),
            Expr::Record { fields, .. } => fields.iter().map(|(_, value)| value).collect(),
            Expr::Written(parts) => parts.iter().filter_map(|part| part.as_ref().err()).collect(),
            Expr::Method { on, args, .. } => std::iter::once(&**on).chain(args).collect(),
            Expr::Invoke { function, args } => std::iter::once(&**function).chain(args).collect(),
            Expr::Binary { sign, left, right } if !sign.may_stop_early() => vec![left, right],

            Expr::Int(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::Text(_)
            | Expr::Bytes(_)
            | Expr::Name(_)
            | Expr::Line(_) => Vec::new(),

            Expr::Unit
            | Expr::NoItems
            | Expr::NoItemsOf(_)
            | Expr::NoEntries
            | Expr::NoEntriesOf(_)
            | Expr::NoMembers
            | Expr::NoMembersOf(_) => Vec::new(),

            one => vec![one.only_part()?],
        })
    }

    /// The value around which this one is, if there is just one and it is always worked out.
    fn only_part(&self) -> Option<&Expr> {
        match self {
            Expr::Borrow(one)
            | Expr::BorrowMut(one)
            | Expr::Deref(one)
            | Expr::Not(one)
            | Expr::Negate(one)
            | Expr::Await(one)
            | Expr::Try(one)
            | Expr::Return(one) => Some(one),

            Expr::Cast { value: one, .. }
            | Expr::As { value: one, .. }
            | Expr::Field { of: one, .. }
            | Expr::Filled { item: one, .. }
            | Expr::IsSome { value: one, .. }
            | Expr::IsLet { value: one, .. }
            | Expr::Matches { value: one, .. } => Some(one),
            _ => None,
        }
    }

    /// Everything right inside of this one, to change it, also what may be left out.
    pub fn all_parts_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            Expr::Items(all) | Expr::Array(all) | Expr::Members(all) | Expr::Tuple(all) => {
                all.iter_mut().collect()
            }
            Expr::Call { args, .. }
            | Expr::Help { args, .. }
            | Expr::HelpAs { args, .. }
            | Expr::Format { args, .. } => args.iter_mut().collect(),

            Expr::Entries(all) => all.iter_mut().flat_map(|(key, value)| [key, value]).collect(),
            Expr::Record { fields, .. } => fields.iter_mut().map(|(_, value)| value).collect(),
            Expr::Written(parts) => {
                parts.iter_mut().filter_map(|part| part.as_mut().err()).collect()
            }
            Expr::Method { on, args, .. } => std::iter::once(&mut **on).chain(args).collect(),
            Expr::Invoke { function, args } => {
                std::iter::once(&mut **function).chain(args).collect()
            }
            Expr::Assert { condition, args, .. } => {
                std::iter::once(&mut **condition).chain(args).collect()
            }

            Expr::Binary { left, right, .. } => vec![left, right],
            Expr::Choose { condition, yes, no } => vec![condition, yes, no],
            Expr::Range { from, to } => {
                std::iter::once(&mut **from).chain(to.as_deref_mut()).collect()
            }
            Expr::Leave { value, .. } => value.as_deref_mut().into_iter().collect(),
            Expr::Labelled { end, .. } => end.as_deref_mut().into_iter().collect(),
            Expr::OrLeave { value, ways, .. } => {
                let ways = ways.iter_mut().map(|(_, way)| way);
                std::iter::once(&mut **value).chain(ways).collect()
            }

            one => one.only_part_mut().into_iter().collect(),
        }
    }

    /// The value around which this one is, if there is just one.
    fn only_part_mut(&mut self) -> Option<&mut Expr> {
        match self {
            Expr::Borrow(one)
            | Expr::BorrowMut(one)
            | Expr::Deref(one)
            | Expr::Not(one)
            | Expr::Negate(one)
            | Expr::Await(one)
            | Expr::Try(one)
            | Expr::Return(one) => Some(one),

            Expr::Cast { value: one, .. }
            | Expr::As { value: one, .. }
            | Expr::Field { of: one, .. }
            | Expr::Filled { item: one, .. }
            | Expr::IsSome { value: one, .. }
            | Expr::IsLet { value: one, .. }
            | Expr::Matches { value: one, .. }
            | Expr::Payload { value: one, .. }
            | Expr::Stored { function: one, .. }
            | Expr::Closure { value: one, .. }
            | Expr::Block { value: one, .. } => Some(one),

            _ => None,
        }
    }

    /// Lets something change the lines right inside of this one, with the value at their end as the last of them.
    pub fn change_lines(&mut self, change: impl FnOnce(&mut Vec<Stmt>)) {
        let (body, end) = match self {
            Expr::Block { body, value, .. } => (body, Some(value)),
            Expr::Labelled { body, end, .. } => (body, end.as_mut()),
            Expr::Function { body, .. } => (body, None),
            _ => return,
        };
        let Some(end) = end else { return change(body) };

        let value = std::mem::replace(&mut **end, Expr::Unit);
        let span = body.last().map(|line| line.span).unwrap_or_default();
        body.push(Stmt { kind: StmtKind::Last(value), span });
        change(body);
        if let Some(Stmt { kind: StmtKind::Last(value), .. }) = body.pop() {
            **end = value;
        }
    }

    /// The lines right inside of this one.
    pub fn lines_mut(&mut self) -> Option<&mut Vec<Stmt>> {
        match self {
            Expr::Block { body, .. }
            | Expr::Labelled { body, .. }
            | Expr::Function { body, .. } => Some(body),
            _ => None,
        }
    }
}
