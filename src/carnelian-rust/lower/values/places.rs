//! Places that are changed.

use crate::lower::declarations::{asked_place, Lowerer};
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::{text, Lowered, Rep};
use crate::program::{self, ExprKind};
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// A place as Rust has to find it to change what is there.
    pub fn place(&mut self, place: &program::Expr) -> Lowered {
        match &place.kind {
            ExprKind::Field { of, name } => {
                let is_error = of.ty.bare().key().is_some_and(|c| self.errors.contains(c));
                let (of, name) =
                    (self.place(of).expr, crate::lower::names::field_name(name, is_error));
                Lowered::new(Expr::Field { of: Box::new(of), name }, Rep::Place)
            }

            ExprKind::Part { of, at } => {
                let of = Box::new(self.place(of).expr);
                Lowered::new(Expr::Field { of, name: at.to_string() }, Rep::Place)
            }

            ExprKind::Known(of) if of.ty.union().is_some() => {
                let variant = format!("{}::{}", crate::lower::types::owned(&of.ty), place.ty.tag());
                let value = Box::new(self.lend(of));
                Lowered::new(Expr::Payload { value, variant }, Rep::MutRef)
            }

            ExprKind::Known(of) => {
                if let Some((name, rep @ (Rep::MutRef | Rep::Place))) =
                    asked_place(of).and_then(|p| self.asked.get(&p))
                {
                    return Lowered::new(Expr::Name(name.clone()), *rep);
                }
                let method = if self.is_boxed_field(of) { "as_deref_mut" } else { "as_mut" };
                let inside = self.place(of).expr.method(method, vec![]);
                Lowered::new(inside.method("unwrap", vec![]), Rep::MutRef)
            }

            ExprKind::Index { of, at } => {
                let args = vec![self.lend(of), self.plain(at), self.line(place.span)];
                Lowered::new(self.help(Helper::ItemMut, args), Rep::MutRef)
            }
            ExprKind::Entry { of, key } => {
                let args = vec![self.lend(of), self.key(key), self.line(place.span)];
                Lowered::new(self.help(Helper::EntryMut, args), Rep::MutRef)
            }

            ExprKind::Method { method: Method::SetDefault, of, args } => {
                let value = self.inserted(of, args);
                Lowered::new(value, Rep::MutRef)
            }
            _ => self.value(place),
        }
    }

    /// `setdefault` looks up by reference when possible, owning the key only on insertion.
    fn inserted(&mut self, of: &program::Expr, args: &[program::Expr]) -> Expr {
        let is_same = of.root().is_some_and(|root| args[0].vars().contains(&root));
        let (key, borrowed) = if args[0].ty.is_plain() || is_same {
            (self.owned(&args[0]), false)
        } else {
            let made = self.value(&args[0]);
            if made.rep == Rep::New || (made.rep == Rep::Place && self.plan.is_last(&args[0])) {
                (made.expr, false)
            } else {
                let key = if args[0].ty == Type::Str { text(made) } else { made.read() };
                (key, true)
            }
        };

        let empty_ctor = match args.get(1).map(|v| &v.kind) {
            Some(ExprKind::List(items)) if items.is_empty() => Some("Vec::new"),
            Some(ExprKind::Dict(pairs)) if pairs.is_empty() => Some("carnelian_std::Dict::new"),
            Some(ExprKind::Set(items)) if items.is_empty() => Some("carnelian_std::Set::new"),
            _ => None,
        };
        if let Some(ctor) = empty_ctor {
            let method = if borrowed { "get_or_insert_ref_with" } else { "get_or_insert_with" };
            return self.place(of).expr.method(method, vec![key, Expr::name(ctor)]);
        }

        let value = args.get(1).map_or_else(|| Expr::name("None"), |v| self.owned(v));
        let method = if borrowed { "get_or_insert_ref" } else { "get_or_insert" };
        self.place(of).expr.method(method, vec![key, value])
    }

    /// A mutable receiver for a Rust trait, through another handle to the same object.
    pub fn lend_receiver(&mut self, place: &program::Expr) -> Expr {
        if self.is_handle(&place.ty) {
            return Expr::BorrowMut(Box::new(self.owned(place)));
        }
        self.lend(place)
    }

    /// `&mut place`.
    pub fn lend(&mut self, place: &program::Expr) -> Expr {
        let is_any = matches!(place.ty, Type::Any(..));
        let place = self.place(place);

        match place.rep {
            Rep::New | Rep::Place | Rep::MutRef if is_any => place.expr.method("as_mut", vec![]),
            Rep::New | Rep::Place => Expr::BorrowMut(Box::new(place.expr)),
            _ => place.expr,
        }
    }

    /// A key, to look for it.
    pub fn key(&mut self, key: &program::Expr) -> Expr {
        match key.ty {
            Type::Str => text(self.value(key)),
            Type::Bytes => self.read_exactly(key),
            Type::Maybe(_) if !key.ty.is_plain() => self.owned(key).borrow(),
            ref ty if !ty.is_plain() => self.read(key),
            _ => self.plain(key).borrow(),
        }
    }
}
