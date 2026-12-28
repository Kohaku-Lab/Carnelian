//! Which lists are one and the same under two names.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::Type;

/// Who else holds a list.
#[derive(Clone, Debug, PartialEq)]
pub enum Owner {
    /// Nobody: it was made here, and only this name has it.
    Own,
    /// Whoever called the function.
    Caller,
    /// Something in this function, in words that follow the name of the list.
    Shared(String),
}

impl Checker {
    /// Who holds the list that `name` gets with `value`.
    pub fn owner(&mut self, name: &str, value: &Expr) -> Owner {
        if !matches!(value.ty, Type::List(_)) {
            return Owner::Own;
        }

        match &value.kind {
            ExprKind::Local(from) if from == name => self.locals[name].owner.clone(),
            ExprKind::Local(from) => {
                self.hold(value, &format!("is the same list as `{name}`"));
                Owner::Shared(format!("is the same list as `{from}`"))
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => {
                Owner::Shared("is a part of another value".to_owned())
            }

            ExprKind::Call { function, args } => {
                match args.iter().any(|arg| self.is_in(&value.ty, &arg.ty)) {
                    true => Owner::Shared(format!("may be a part of what `{function}` was given")),
                    false => Owner::Own,
                }
            }
            _ => Owner::Own,
        }
    }

    /// Notes that something else has a list with a name now; `how` follows that name.
    pub fn hold(&mut self, value: &Expr, how: &str) {
        let (ExprKind::Local(name), Type::List(_)) = (&value.kind, &value.ty) else {
            return;
        };

        if let Some(local) = self.locals.get_mut(name) {
            if local.owner == Owner::Own {
                local.owner = Owner::Shared(how.to_owned());
            }
        }
    }

    /// Notes that what a call was given may be in what it gives.
    pub fn hold_args(&mut self, function: &str, args: &[Expr], gives: &Type) {
        for arg in args {
            if self.is_in(&arg.ty, gives) {
                self.hold(arg, &format!("may be a part of what `{function}` gave"));
            }
        }
    }

    /// Says so when changing the list `name` would change something else too.
    pub fn may_change(&mut self, name: &str, span: Span) {
        let message = match &self.locals[name].owner {
            Owner::Own => return,
            Owner::Caller => format!("`{name}` belongs to the caller, and would change there too"),
            Owner::Shared(how) => format!("`{name}` {how}, and both would change"),
        };

        let own = format!("own = [one for one in {name}]");
        self.wrong_type(span, message, "change a list of your own", own);
    }

    /// Whether a value of type `outer` can hold one of type `inner`, or be one.
    fn is_in(&self, inner: &Type, outer: &Type) -> bool {
        let mut seen = HashSet::new();
        let mut open = vec![outer.clone()];

        while let Some(ty) = open.pop() {
            if ty == *inner {
                return true;
            }

            match ty {
                Type::List(item) => open.push(*item),
                Type::Class(name) if seen.insert(name.clone()) => {
                    let fields = self.heads.get(&name).map_or(&[][..], |head| &head.params);
                    open.extend(fields.iter().map(|field| field.ty.clone()));
                }
                _ => {}
            }
        }

        false
    }
}
