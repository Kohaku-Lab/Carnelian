//! Going through a value and everything in it.

use std::collections::HashSet;

use crate::program::{Each, Expr, ExprKind, Lent, Piece, Rescue, Slot, Source, VarId};
use crate::source::Span;
use crate::types::builtins::Function;

impl Expr {
    /// The values right inside this one.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::BigInt(..)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_) => vec![],
            ExprKind::Local(_) | ExprKind::Broken | ExprKind::Nothing | ExprKind::Bytes(_) => {
                vec![]
            }
            ExprKind::Const(_) | ExprKind::ClassConst { .. } => vec![],

            ExprKind::ToFloat(inner) | ExprKind::Negate(inner) => vec![inner],
            ExprKind::Distinct(inner) => vec![inner],
            ExprKind::Widened(inner) | ExprKind::Narrowed(inner) => vec![inner],
            ExprKind::Part { of, .. } => vec![of],
            ExprKind::Truth(inner) | ExprKind::Not(inner) => vec![inner],
            ExprKind::Lend(inner) | ExprKind::Give(inner) => vec![inner],
            ExprKind::AsAny(inner) | ExprKind::Open { value: inner, optional: _ } => vec![inner],
            ExprKind::Closure(one) => one.looks.iter().collect(),
            ExprKind::CallValue { of, args } => std::iter::once(&**of).chain(args).collect(),
            ExprKind::Some(inner) | ExprKind::Known(inner) => vec![inner],
            ExprKind::IsNone { of, .. } | ExprKind::Field { of, .. } => vec![of],

            ExprKind::IsVariant { of, variant: _ } | ExprKind::IsInstance { of, target: _ } => {
                vec![of]
            }
            ExprKind::Arithmetic { left, right, .. }
            | ExprKind::Logic { left, right, .. }
            | ExprKind::Compare { left, right, .. }
            | ExprKind::Join { left, right } => vec![left, right],
            ExprKind::Index { of, at } => vec![of, at],
            ExprKind::Contains { of, item } => vec![item, of],
            ExprKind::Hold { value, body, .. } => vec![value, body],
            ExprKind::Choice { condition, yes, no } => vec![condition, yes, no],

            ExprKind::Method { of, args, .. } | ExprKind::CallMethod { of, args, .. } => {
                std::iter::once(&**of).chain(args).collect()
            }
            ExprKind::Handled { call, how, .. } => {
                std::iter::once(&**call).chain(how.error()).collect()
            }
            ExprKind::Leave(how, _) => how.error().into_iter().collect(),
            ExprKind::Rust(call) => call.values(),

            _ => self.children_of_lists(),
        }
    }

    /// The values right inside one that works on a list.
    fn children_of_lists(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Options { parts, reserved: _ } => parts.iter().collect(),
            ExprKind::Call { args, .. }
            | ExprKind::Make { args, .. }
            | ExprKind::Fields { args, .. }
            | ExprKind::Builtin { args, .. }
            | ExprKind::Variant { args, .. }
            | ExprKind::Spread(args)
            | ExprKind::Set(args)
            | ExprKind::Tuple(args)
            | ExprKind::List(args) => args.iter().collect(),

            ExprKind::CallStatic(one) => one.args.iter().collect(),
            ExprKind::Slice { of, from, to, step } => {
                let ends = from.iter().chain(to).chain(step).map(|end| &**end);
                std::iter::once(&**of).chain(ends).collect()
            }
            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                one.each.values().into_iter().chain([&one.element]).collect()
            }
            ExprKind::DictComprehension(one) => {
                one.each.values().into_iter().chain([&one.key, &one.value]).collect()
            }

            ExprKind::Dict(entries) => entries.iter().flat_map(|(key, one)| [key, one]).collect(),
            ExprKind::Entry { of, key } => vec![of, key],
            ExprKind::Test(one) => one.each.values().into_iter().chain([&one.condition]).collect(),
            ExprKind::Format(pieces) => pieces.iter().filter_map(Piece::value).collect(),
            ExprKind::Repeat { of, times } => vec![of, times],

            ExprKind::Sort(one) | ExprKind::Sorted(one) => {
                let key = one.key.iter().map(|key| &key.value);
                std::iter::once(&one.list).chain(key).chain(&one.reverse).collect()
            }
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

    /// What a call lends, with the values that it may look at, if its result is a `view`.
    pub fn lends(&self) -> Option<(&Lent, Vec<&Expr>)> {
        match &self.kind {
            ExprKind::Call { args, lent: Some(lent), .. } => Some((lent, lent.sources(None, args))),
            ExprKind::CallStatic(one) => {
                one.lent.as_deref().map(|lent| (lent, lent.sources(None, &one.args)))
            }
            ExprKind::CallMethod { of, args, lent: Some(lent), .. } => {
                Some((lent, lent.sources(Some(of), args)))
            }
            _ => None,
        }
    }

    /// The variables that are named in it, those of its own items among them.
    pub fn vars(&self) -> HashSet<VarId> {
        let mut vars = HashSet::new();

        self.walk(&mut |one| match &one.kind {
            ExprKind::Local(var) | ExprKind::Hold { var, .. } => {
                vars.insert(*var);
            }
            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                vars.extend(one.each.levels().flat_map(|each| &each.items));
            }

            ExprKind::DictComprehension(one) => {
                vars.extend(one.each.levels().flat_map(|each| &each.items))
            }
            ExprKind::Test(one) => vars.extend(one.each.levels().flat_map(|each| &each.items)),
            ExprKind::Sort(one) | ExprKind::Sorted(one) => {
                vars.extend(one.key.as_ref().map(|key| key.item))
            }
            _ => {}
        });

        vars
    }

    /// The functions that are called in it.
    pub fn functions(&self) -> HashSet<&str> {
        let mut functions = HashSet::new();

        self.walk(&mut |one| {
            if let ExprKind::Call { function, .. } = &one.kind {
                functions.insert(function.as_str());
            }
        });

        functions
    }

    /// Whether working it out may do more than give a value, or take long.
    pub fn does_something(&self) -> bool {
        let mut found = false;
        self.walk(&mut |one| {
            let is_call = match one.kind {
                ExprKind::Call { .. } | ExprKind::CallStatic(_) | ExprKind::CallMethod { .. } => {
                    true
                }
                ExprKind::CallValue { .. } | ExprKind::Rust(_) => true,

                ExprKind::Handled { .. } | ExprKind::Leave(..) | ExprKind::Sort(_) => true,
                ExprKind::Builtin { function, .. } => {
                    matches!(function, Function::Print | Function::PrintWith(_) | Function::Input)
                }
                _ => false,
            };

            found |= is_call || one.changed().is_some();
        });
        found
    }

    /// The place that this very value changes when it is worked out, without what is inside of it.
    pub fn changed(&self) -> Option<&Expr> {
        match &self.kind {
            ExprKind::Lend(place) => Some(place),
            ExprKind::CallMethod { of, changes: true, .. } if of.is_place() => Some(of),
            ExprKind::Method { method, of, .. } if method.changes() => Some(of),
            ExprKind::Sort(sort) => Some(&sort.list),
            _ => None,
        }
    }

    /// The places that change when it is worked out.
    pub fn changed_places(&self) -> Vec<&Expr> {
        let mut places = Vec::new();
        self.walk(&mut |one| places.extend(one.changed()));
        places
    }

    /// The variables that change when it is worked out.
    pub fn changed_vars(&self) -> HashSet<VarId> {
        let mut vars = HashSet::new();
        self.walk(&mut |one| vars.extend(one.changed().and_then(Expr::root)));
        vars
    }
}

impl Each {
    /// The successive clauses, outermost first.
    pub fn levels(&self) -> impl Iterator<Item = &Each> {
        std::iter::successors(Some(self), |each| each.next.as_deref())
    }

    /// Where the source stands.
    pub fn source_span(&self) -> Span {
        self.source.values().first().map_or(Span::new(0, 0), |one| one.span)
    }

    /// The values in it, those of the source first.
    pub fn values(&self) -> Vec<&Expr> {
        self.levels()
            .flat_map(|each| each.source.values().into_iter().chain(&each.conditions))
            .collect()
    }
}

impl Source {
    /// Whether one of its items may be an error.
    pub fn may_fail(&self) -> bool {
        match self {
            Source::Rust { fails, .. } => fails.is_some(),
            Source::Enumerate { of, .. } | Source::Reversed(of) => of.may_fail(),
            Source::Zip(parts) => parts.iter().any(Source::may_fail),
            _ => false,
        }
    }

    /// The values in it.
    pub fn values(&self) -> Vec<&Expr> {
        match self {
            Source::List(of) | Source::Chars(of) => vec![of],
            Source::Applied(one) => one.each.values().into_iter().chain([&one.element]).collect(),
            Source::Rust { of, fails, .. } => {
                let error = fails.as_ref().and_then(|one| match &one.how {
                    Rescue::Other(error) => Some(error.as_ref()),
                    _ => None,
                });
                [of].into_iter().chain(error).collect()
            }

            Source::Keys(of) | Source::Values(of) | Source::Items(of) => vec![of],
            Source::Set(of) | Source::Bytes(of) => vec![of],
            Source::Range { from, to, step } => {
                let ends = from.iter().chain([to]).chain(step);
                ends.map(|end| &**end).collect()
            }
            Source::Reversed(of) => of.values(),
            Source::Enumerate { of, from } => of.values().into_iter().chain(from).collect(),
            Source::Zip(parts) => parts.iter().flat_map(Source::values).collect(),
        }
    }
}

impl Slot {
    /// The variables in it.
    pub fn vars(&self) -> Vec<VarId> {
        match self {
            Slot::One(var) => vec![*var],
            Slot::Several(slots) | Slot::List(slots, _) => {
                slots.iter().flat_map(Slot::vars).collect()
            }
        }
    }
}

impl Piece {
    /// The value in it, if it is no text.
    fn value(&self) -> Option<&Expr> {
        match self {
            Piece::Text(_) => None,
            Piece::Value { value, .. } => Some(value),
        }
    }
}

impl Rescue {
    /// The error that is made, if there is one.
    pub fn error(&self) -> Option<&Expr> {
        match self {
            Rescue::Other(error) => Some(error),
            Rescue::Pass | Rescue::Stop => None,
        }
    }
}
