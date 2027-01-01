//! Places: variables, and the parts of what they hold.

use crate::program::{Expr, ExprKind, VarId};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// One step from a value to a part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Field(String),
    /// Some item or entry. Which one it is only the running program knows.
    Item,
}

impl Expr {
    /// Whether this reads an object as one of the class that the program asked it for.
    pub fn is_kind_read(&self) -> bool {
        let ExprKind::Known(of) = &self.kind else { return false };
        if of.ty.error_family().is_some() {
            return self.ty.error_family().is_some()
                || matches!(&self.ty, Type::Rust(one) if one.path == "crn::ParseError");
        }
        matches!((&of.ty, &self.ty), (Type::Class(one, _), Type::Class(other, _)) if one != other)
    }

    /// The original union when the context needs the full set of alternatives.
    pub fn whole_union(self) -> Expr {
        match self.kind {
            ExprKind::Known(inner) if inner.ty.union().is_some() => *inner,
            _ => self,
        }
    }

    /// The variable that holds this value, or that this value is a part of.
    pub fn root(&self) -> Option<VarId> {
        match &self.kind {
            ExprKind::Local(var) => Some(*var),
            _ => self.part_of()?.root(),
        }
    }

    /// The value that this one is right inside of.
    pub fn part_of(&self) -> Option<&Expr> {
        match &self.kind {
            ExprKind::Known(of)
            | ExprKind::Field { of, .. }
            | ExprKind::Part { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. }
            | ExprKind::Slice { of, step: None, .. }
            | ExprKind::Method { method: Method::SetDefault, of, .. } => Some(of),
            _ => None,
        }
    }

    /// The text that this cuts into pieces, without the space at its ends, if it does so.
    pub fn cut_text(&self) -> Option<&Expr> {
        let ExprKind::Method { method: Method::Split, of, args } = &self.kind else {
            return None;
        };
        let is_plain_split = of.ty == Type::Str
            && args.len() <= 1
            && args.first().is_none_or(|arg| match &arg.kind {
                ExprKind::Some(inner) => inner.ty == Type::Str,
                _ => arg.ty == Type::Str,
            });
        if !is_plain_split {
            return None;
        }

        match &of.kind {
            ExprKind::Method { method: Method::Strip, of, args } if args.is_empty() => Some(of),
            _ => Some(of),
        }
    }

    /// Whether something in it could be `None`, and is known not to be.
    pub fn asks(&self) -> bool {
        let mut found = false;
        self.walk(&mut |one| found |= matches!(one.kind, ExprKind::Known(_)));
        found
    }

    /// Whether this is a variable or a field of one, which stays where it is.
    pub fn is_steady(&self) -> bool {
        match &self.kind {
            ExprKind::Local(_) => true,
            ExprKind::Known(of) | ExprKind::Field { of, .. } | ExprKind::Part { of, .. } => {
                of.is_steady()
            }
            _ => false,
        }
    }

    /// Whether Rust comes to this place without a call. Only then it can wait with a change until it
    /// has everything that the change needs.
    pub fn is_direct(&self) -> bool {
        match &self.kind {
            ExprKind::Local(_) => true,
            ExprKind::Field { of, .. } | ExprKind::Part { of, .. } => of.is_direct(),
            _ => false,
        }
    }

    /// Whether this expression makes an object or returns one of its own, not a view.
    pub fn is_temporary(&self) -> bool {
        match &self.kind {
            ExprKind::Make { .. }
            | ExprKind::Variant { .. }
            | ExprKind::Builtin { function: Function::Clone | Function::CloneRound, .. }
            | ExprKind::Call { lent: None, .. }
            | ExprKind::CallMethod { lent: None, .. } => true,
            ExprKind::Hold { body, .. } => body.is_temporary(),
            ExprKind::Handled { call, .. } => call.is_temporary(),
            _ => false,
        }
    }

    /// The value that was written, where this stands for one that may be something else, too.
    pub fn itself(&self) -> &Expr {
        match &self.kind {
            ExprKind::AsAny(inner) | ExprKind::Some(inner) => inner.itself(),
            ExprKind::Variant { args, .. } if self.ty.bare().union().is_some() => match &args[..] {
                [inner] => inner.itself(),
                _ => self,
            },
            _ => self,
        }
    }

    /// Whether this is a variable or a part of one, which can be changed there.
    pub fn is_place(&self) -> bool {
        match &self.kind {
            ExprKind::Local(_) => true,
            ExprKind::Known(of)
            | ExprKind::Field { of, .. }
            | ExprKind::Part { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. }
            | ExprKind::Method { method: Method::SetDefault, of, .. } => of.is_place(),
            _ => self.gives_an_object(),
        }
    }

    /// Whether this is a call whose object somebody else may have, too, and see a change of it.
    fn gives_an_object(&self) -> bool {
        let is_call = matches!(
            self.kind,
            ExprKind::Call { .. }
                | ExprKind::CallMethod { .. }
                | ExprKind::CallStatic(_)
                | ExprKind::CallValue { .. }
                | ExprKind::Method { .. }
                | ExprKind::Handled { .. }
        );
        is_call && self.ty.bare().can_change()
    }

    /// A call that both ensures an entry exists and lends it to the caller.
    pub fn inserts_entry(&self) -> bool {
        matches!(self.kind, ExprKind::Method { method: Method::SetDefault, .. })
    }

    /// Whether this is a place that stays the same as long as no variable in it changes.
    pub fn is_fixed(&self) -> bool {
        let is_known =
            |at: &Expr| at.is_steady() || matches!(at.kind, ExprKind::Int(_) | ExprKind::Text(_));

        match &self.kind {
            ExprKind::Local(_) => true,
            ExprKind::Known(of) | ExprKind::Field { of, .. } | ExprKind::Part { of, .. } => {
                of.is_fixed()
            }
            ExprKind::Index { of, at } => of.is_fixed() && is_known(at),
            ExprKind::Entry { of, key } => of.is_fixed() && is_known(key),
            _ => false,
        }
    }

    /// The steps from the variable to this place.
    fn steps(&self) -> Vec<Step> {
        let (of, step) = match &self.kind {
            ExprKind::Field { of, name } => (of, Step::Field(name.clone())),
            ExprKind::Part { of, at } => (of, Step::Field(at.to_string())),
            ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. }
            | ExprKind::Method { method: Method::SetDefault, of, .. } => (of, Step::Item),
            ExprKind::Known(of) | ExprKind::Slice { of, step: None, .. } => return of.steps(),
            _ => return Vec::new(),
        };

        let mut steps = of.steps();
        steps.push(step);
        steps
    }

    /// Whether `other` is this place or a part of it, as far as anybody can tell before.
    pub fn holds(&self, other: &Expr) -> bool {
        self.root().is_some()
            && self.root() == other.root()
            && other.steps().starts_with(&self.steps())
    }

    /// Whether a change of one of two places can be seen in the other.
    pub fn overlaps(&self, other: &Expr) -> bool {
        self.holds(other) || other.holds(self)
    }

    /// Whether a change of `place` can be seen in this value once it is there: in a place, in a part of one, or in
    /// what a function lends.
    pub fn is_touched_by(&self, place: &Expr) -> bool {
        if self.root().is_some() {
            return place.overlaps(self);
        }
        let is_touched = |one: &&Expr| one.is_touched_by(place);
        match &self.kind {
            ExprKind::Handled { call, .. } => call.is_touched_by(place),
            _ => match self.lends() {
                Some((_, sources)) => sources.iter().any(is_touched),
                None => self.part_of().is_some_and(|of| of.is_touched_by(place)),
            },
        }
    }

    /// The places in this value, each as long as it was written.
    pub fn places(&self) -> Vec<&Expr> {
        if !self.is_place() {
            return self.children().into_iter().flat_map(Expr::places).collect();
        }

        // The numbers and keys on the way are values of their own.
        let mut places = vec![self];

        let mut here = self;
        loop {
            let (of, inside) = match &here.kind {
                ExprKind::Known(of) | ExprKind::Field { of, .. } | ExprKind::Part { of, .. } => {
                    (of, None)
                }
                ExprKind::Index { of, at } => (of, Some(at)),
                ExprKind::Entry { of, key } => (of, Some(key)),
                _ => return places,
            };

            places.extend(inside.into_iter().flat_map(|one| one.places()));
            here = of;
        }
    }
}
