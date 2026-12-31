//! Results that look at what the function was given.

mod returned;

use crate::check::checker::{Checker, Head};
use crate::program::{Lent, Mode, Stmt};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// Whether a function gives a value of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    None,
    /// `view T`, or `view T | None`. It `is_open` where whoever calls it chooses the type.
    Whole { is_open: bool },
    /// `list[view T]`
    Items { is_open: bool },
}

impl Checker {
    /// The type of a result, and whether it is a `view`.
    pub fn result_type(&mut self, written: &tree::TypeName) -> (Type, View) {
        let own = |one: &tree::TypeName| tree::TypeName { is_view: false, ..one.clone() };

        let (written, is_list) = match written.args.as_slice() {
            _ if written.is_view => (own(written), false),
            [item] if item.is_view && written.name.text == "list" => {
                (tree::TypeName { args: vec![own(item)], ..written.clone() }, true)
            }
            _ if written.is_own => {
                let ty = self.type_of(&tree::TypeName { is_own: false, ..written.clone() });
                self.can_be_own(written, &ty, &format!("-> {ty}"));
                return (Type::Own(Box::new(ty)), View::None);
            }

            parts if written.name.text == "tuple" && parts.iter().any(|part| part.is_own) => {
                let parts = parts.iter().map(|part| self.part_type(part)).collect();
                return (Type::Tuple(parts), View::None);
            }
            _ => return (self.type_of(written), View::None),
        };

        let ty = self.type_of(&written);
        let seen = if is_list { item_of(&ty) } else { ty.bare() };
        if matches!(seen, Type::Function(_)) {
            let message = format!("{seen} is already a handle");
            self.wrong_type(written.name.span, message, "leave out `view`", format!("-> {ty}"));
            return (ty, View::None);
        }

        let is_small = seen.is_plain() && *seen != Type::Broken;
        let is_strange = is_list && matches!(seen, Type::Maybe(_));
        if !is_small && !is_strange {
            let is_open = matches!(seen, Type::Param(_));
            let view = if is_list { View::Items { is_open } } else { View::Whole { is_open } };
            return (ty, view);
        }

        let message = match is_strange {
            true => "a list of views holds no None".to_owned(),
            false => format!("{seen} is so small that it is always copied"),
        };
        self.wrong_type(written.name.span, message, "give it as it is", format!("-> {ty}"));
        (ty, View::None)
    }

    /// What a function lends, where it has something to lend.
    pub fn lending(
        &mut self,
        function: &tree::Function,
        head: &Head,
        body: &[Stmt],
    ) -> Option<Lent> {
        let lent = self.lent_by(head);
        self.lends_out(body);
        if let (Some(lent), Some(written)) = (&lent, &function.gives) {
            self.has_something_to_lend(lent, head, written.name.span);
        }
        lent
    }

    /// What the result of a function may look at. That follows from the types alone, so whoever calls it needs to
    /// know nothing about its lines. A method may always give a part of its `self`.
    pub fn lent_by(&self, head: &Head) -> Option<Lent> {
        let (wanted, is_list, is_open) = match head.view {
            View::None => return None,
            View::Whole { is_open } => (head.gives.bare(), false, is_open),
            View::Items { is_open } => (item_of(&head.gives), true, is_open),
        };

        let is_read = |mode: Mode| mode == Mode::Read;
        let holds = |ty: &Type| self.may_hold(ty, wanted, &mut Vec::new());
        let params = head.params.iter().enumerate();
        let params = params.filter(|(_, one)| is_read(one.mode) && holds(&one.ty));
        Some(Lent {
            is_list,
            is_open,
            me: head.receiver.is_some_and(is_read),
            params: params.map(|(at, _)| at).collect(),
        })
    }

    /// Whether something of the type `wanted` may be in a value of type `of`.
    fn may_hold(&self, of: &Type, wanted: &Type, seen: &mut Vec<Type>) -> bool {
        // What stands right in something can be looked at as well as what a pointer leads to.
        let of = of.bare().held();
        if of.bare() == wanted.held() {
            return true;
        }
        if seen.contains(of) {
            return false;
        }
        seen.push(of.clone());

        let mut any = |ty: &Type| self.may_hold(ty, wanted, seen);
        match of.bare() {
            Type::List(item) | Type::Set(item) => any(item),
            Type::Dict(key, value) => any(key) || any(value),
            Type::Tuple(parts) => parts.iter().any(any),

            Type::Class(name, _) => {
                let fields = self.heads.get(&name.path).into_iter().flat_map(|head| &head.params);
                fields.into_iter().any(|one| any(&self.inside(of.bare(), &one.ty)))
            }
            Type::Enum(one) => {
                let heads = self.variants.get(&one.name).into_iter().flatten();
                heads.flat_map(|(_, head)| &head.params).any(|part| any(&part.ty))
            }

            // Nobody knows what is in these.
            Type::Any(..) | Type::Rust(_) => true,
            Type::Param(one) => !one.traits.is_empty(),
            _ => false,
        }
    }

    /// Checks that a `view` can look at something that is there after the function.
    pub fn has_something_to_lend(&mut self, lent: &Lent, head: &Head, span: Span) {
        if lent.me || !lent.params.is_empty() {
            return;
        }
        let wanted = if lent.is_list { item_of(&head.gives) } else { head.gives.bare() };
        let message =
            format!("nothing that this function reads has {wanted} in it, so nobody keeps it");
        let write = format!("-> {}", head.gives);
        self.wrong_type(span, message, "give a value of its own", write);
    }
}

/// The type of the items of a list.
fn item_of(ty: &Type) -> &Type {
    match ty {
        Type::List(item) => item,
        ty => ty,
    }
}
