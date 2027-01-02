//! Going through a value and everything in it.

use crate::contracts::changes;
use std::collections::HashSet;

use crate::program::{Each, Expr, ExprKind, Lent, Piece, Rescue, Slot, Source, VarId};
use crate::source::Span;

impl Expr {
    /// The values right inside this one.
    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::BigInt(..)
            | ExprKind::Limit(_)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_) => vec![],

            ExprKind::Local(_) | ExprKind::Broken | ExprKind::Nothing => vec![],
            ExprKind::Bytes(_) | ExprKind::Const(_) => vec![],

            ExprKind::ToFloat(inner) | ExprKind::Negate(inner) => vec![inner],
            ExprKind::Widened(inner) | ExprKind::Narrowed(inner) => vec![inner],
            ExprKind::Truth(inner) | ExprKind::Not(inner) => vec![inner],

            ExprKind::Lend(inner)
            | ExprKind::Give(inner)
            | ExprKind::View(inner)
            | ExprKind::Own(inner)
            | ExprKind::Distinct(inner)
            | ExprKind::Some(inner)
            | ExprKind::Known(inner) => vec![inner],

            ExprKind::AsAny(inner) | ExprKind::Open { value: inner, optional: _ } => vec![inner],
            ExprKind::Closure(one) => one.looks.iter().collect(),
            ExprKind::Iterate(_, args) => args.iter().collect(),
            ExprKind::CallValue { of, args } => std::iter::once(&**of).chain(args).collect(),
            ExprKind::IsNone { of, .. } | ExprKind::Field { of, .. } => vec![of],
            ExprKind::Part { of, .. } | ExprKind::IsVariant { of, .. } => vec![of],
            ExprKind::IsInstance { of, .. } => vec![of],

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
            ExprKind::Rust(call) => call.values(),

            _ => self.children_of_lists(),
        }
    }

    /// The values right inside one that works on a list.
    fn children_of_lists(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Fallback { yes, no, .. } => vec![yes, no],
            ExprKind::Feed { of, items, .. } => vec![of, items],
            ExprKind::Acquire { value, body, .. } => vec![value, body],
            ExprKind::Options { parts, reserved: _ } => parts.iter().collect(),

            ExprKind::Call { args, .. }
            | ExprKind::Make { args, .. }
            | ExprKind::Fields { args, .. }
            | ExprKind::Builtin { args, .. }
            | ExprKind::Variant { args, .. }
            | ExprKind::Spread(args)
            | ExprKind::Set(args)
            | ExprKind::Tuple(args)
            | ExprKind::Fixed(args)
            | ExprKind::List(args) => args.iter().collect(),

            ExprKind::CallStatic(one) => one.args.iter().chain(one.by.as_deref()).collect(),
            ExprKind::ClassConst { by, .. } => by.as_deref().into_iter().collect(),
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
            ExprKind::Format(pieces) => pieces.iter().flat_map(Piece::values).collect(),
            ExprKind::Repeat { of, times } => vec![of, times],

            ExprKind::Sort(one) | ExprKind::Sorted(one) | ExprKind::Best(one) => {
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
            ExprKind::Local(var) | ExprKind::Hold { var, .. } | ExprKind::Acquire { var, .. } => {
                vars.insert(*var);
            }
            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                vars.extend(one.each.levels().flat_map(|each| &each.items));
            }

            ExprKind::DictComprehension(one) => {
                vars.extend(one.each.levels().flat_map(|each| &each.items))
            }
            ExprKind::Test(one) => vars.extend(one.each.levels().flat_map(|each| &each.items)),
            ExprKind::Sort(one) | ExprKind::Sorted(one) | ExprKind::Best(one) => {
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

    /// The place that this very value changes when it is worked out, without what is inside of it.
    pub fn changed(&self) -> Option<&Expr> {
        match &self.kind {
            ExprKind::Lend(place) => Some(place),
            ExprKind::CallMethod { of, changes: true, .. } if of.is_place() => Some(of),
            ExprKind::Method { method, of, .. } | ExprKind::Feed { method, of, .. }
                if changes(*method, &of.ty) =>
            {
                Some(of)
            }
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
            .flat_map(|each| {
                each.source
                    .values()
                    .into_iter()
                    .chain(each.bindings.iter().flat_map(|line| line.values()))
                    .chain(&each.conditions)
            })
            .collect()
    }
}

impl Source {
    /// Whether one of its items may be an error.
    pub fn may_fail(&self) -> bool {
        match self {
            Source::Rust { fails, .. } | Source::Iter { fails, .. } => fails.is_some(),
            Source::Enumerate { of, .. } | Source::Reversed(of) => of.may_fail(),
            Source::Zip(parts, _) => parts.iter().any(Source::may_fail),
            _ => false,
        }
    }

    /// The values in it.
    pub fn values(&self) -> Vec<&Expr> {
        match self {
            Source::List(of) | Source::Chars(of) => vec![of],
            Source::Applied(one) => one.each.values().into_iter().chain([&one.element]).collect(),
            Source::Rust { of, fails, .. } | Source::Iter { of, fails, .. } => {
                let error = fails.as_ref().and_then(|one| match &one.how {
                    Rescue::Other(error) => Some(&error.value),
                    _ => None,
                });
                [of].into_iter().chain(error).collect()
            }

            Source::Keys(of) | Source::Values(of) | Source::Items(of) => vec![of],
            Source::Set(of) | Source::Bytes(of, _) => vec![of],
            Source::Range { from, to, step } => {
                let ends = from.iter().chain([to]).chain(step);
                ends.map(|end| &**end).collect()
            }
            Source::Reversed(of) => of.values(),
            Source::Backward { list, count } => vec![list, count],
            Source::Enumerate { of, from } => of.values().into_iter().chain(from).collect(),

            Source::Zip(parts, strict) => {
                parts.iter().flat_map(Source::values).chain(strict.as_deref()).collect()
            }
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
    /// A hole and its width and precision, in evaluation order.
    fn values(&self) -> impl Iterator<Item = &Expr> {
        let (one, sizes) = match self {
            Piece::Text(_) => (None, &[][..]),
            Piece::Value { value, sizes, .. } => (Some(value), sizes.as_slice()),
        };
        one.into_iter().chain(sizes)
    }
}

impl Rescue {
    /// The error that is made, if there is one.
    pub fn error(&self) -> Option<&Expr> {
        match self {
            Rescue::Other(error) => Some(&error.value),
            Rescue::Pass | Rescue::Stop => None,
        }
    }
}
