//! Fields and methods of the actual failure known by an ancestor's name.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::Home;
use crate::layout;
use crate::steps::Slot;
use crate::types::Type;

impl Plain<'_> {
    /// One member access on the actual payload, including inherited fields and methods.
    fn project_error(
        &self,
        value: Expr,
        types: &[Type],
        write: bool,
        member: impl Fn(Expr) -> Expr,
    ) -> Expr {
        let mut body = vec![Ok("{ let failure = ".to_owned())];
        append(&mut body, value);
        body.push(Ok("; ".into()));
        let get = if write { "downcast_mut" } else { "downcast_ref" };
        for ty in types {
            if ty.error_family().is_some() {
                continue;
            }

            let mut rust = layout::rust(ty, Home::Own);
            if rust == "crn::ParseError" {
                rust = "carnelian_std::Parsed".into();
            }
            let children = ty.key().into_iter().flat_map(|key| self.children_of(key));
            for name in std::iter::once(rust).chain(children) {
                body.push(Ok(format!("if failure.is::<{name}>() {{ ")));
                let borrow = Expr::name(&format!("failure.{get}::<{name}>().unwrap()"));
                append(&mut body, member(borrow));
                body.push(Ok(" } else ".into()));
            }
        }

        if types.iter().any(|ty| ty.error_family().is_some()) {
            body.push(Ok("{ failure.message() } }".into()));
        } else {
            body.push(Ok("{ unreachable!() } }".into()));
        }
        Expr::Written(body)
    }

    /// A field borrowed for a read, an assignment, or a compound update.
    pub fn projected_field(&self, root: Slot, field: &str, write: bool) -> Expr {
        let ty = &self.body.slots[root].ty;
        let types = ty.alternatives().unwrap_or(std::slice::from_ref(ty));
        let value = if self.payloads.projected.contains(&root) {
            self.name(root).deref()
        } else {
            self.name(root)
        };
        let field = self.field(root, field);
        let failure = borrow(value, write);
        self.project_error(failure, types, write, |of| {
            borrow(Expr::Field { of: Box::new(of), name: field.clone() }, write)
        })
    }

    /// A method invoked on a mutable projection, with the same receiver as a field update.
    pub fn projected_method(&self, root: Slot, name: &str, args: Vec<Expr>) -> Expr {
        let types = std::slice::from_ref(&self.body.slots[root].ty);
        let failure = borrow(self.name(root).deref(), true);
        self.project_error(failure, types, true, |of| of.own_method(name, args.clone()))
    }
}

/// A complete statement or block value, with its borrowing operator outside the expression.
fn append(body: &mut Vec<Result<String, Expr>>, value: Expr) {
    let (prefix, inner) = match value {
        Expr::Borrow(value) => ("&", *value),
        Expr::BorrowMut(value) => ("&mut ", *value),
        value => ("", value),
    };
    body.push(Ok(prefix.into()));
    body.push(Err(inner));
}

/// A fresh borrow, leaving a mutable reference available for the next access.
fn borrow(place: Expr, write: bool) -> Expr {
    if write {
        Expr::BorrowMut(Box::new(place))
    } else {
        place.borrow()
    }
}
