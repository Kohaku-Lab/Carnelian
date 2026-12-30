//! New things.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::{From, Home};
use crate::layout;
use crate::steps::{Line, Make, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// Something new. Its parts are kept as the line says.
    pub(super) fn makes(&mut self, line: &Line, into: Slot, what: &Make) -> Expr {
        let ty = &self.body.slots[into].ty;
        self.comes = if matches!(what, Make::Const { .. }) { From::Anyone } else { From::New };
        let count = what.parts().len();
        let mut parts: Vec<Expr> = (0..count).map(|at| self.given(line, at)).collect();

        let made = match what {
            Make::Int(number) => Expr::Int(*number),
            Make::BigInt(digits, base) => {
                let args = vec![Expr::Text(digits.clone()), Expr::Int(i64::from(*base))];
                Expr::Call { function: "carnelian_std::bigint::literal".to_owned(), args }
            }
            Make::Float(number) => Expr::Float(*number),
            Make::Bool(value) => Expr::Bool(*value),
            Make::Nothing if *ty == Type::None => Expr::Unit,
            Make::Nothing => Expr::name("None"),

            Make::Text(text) => return self.literal(into, Expr::Text(text.clone())),
            Make::Written(span) => {
                let text = self.places.written(*span);
                return self.literal(into, Expr::Text(text));
            }
            Make::Bytes(all) => return self.literal(into, Expr::Bytes(all.clone())),

            Make::Const { of, name, lazy } => {
                return self.constant(into, of.as_deref(), name, *lazy)
            }
            Make::Some(_) => Expr::call("Some", parts.remove(0)),
            Make::Tuple(_) => Expr::Tuple(parts),
            Make::List(_) if parts.is_empty() => Expr::NoItems,
            Make::List(_) => Expr::Items(parts),
            Make::Set(_) if parts.is_empty() => Expr::NoMembers,
            Make::Set(_) => Expr::Members(parts),
            Make::Dict(_) if parts.is_empty() => Expr::NoEntries,

            Make::Dict(_) => {
                let mut parts = parts.into_iter();
                let pair = std::iter::from_fn(|| Some((parts.next()?, parts.next()?)));
                Expr::Entries(pair.collect())
            }
            Make::Object { class, .. } => return self.object(class, parts),
            Make::Variant { of, name, .. } => return self.variant(of, name, parts),
            Make::Closure { .. } => self.no_rust("a function here"),
        };
        self.kept(into, made)
    }

    /// A text or bytes that stand in the program.
    fn literal(&mut self, into: Slot, value: Expr) -> Expr {
        let is_text = matches!(value, Expr::Text(_));
        match (self.homes.kinds[into], is_text) {
            (Home::View(_), true) => value,
            (Home::View(_), false) => value.method("as_slice", vec![]),
            (_, true) => value.method("to_owned", vec![]),
            (_, false) => value.method("to_vec", vec![]),
        }
    }

    /// The value of a constant. An object is the same one for everybody.
    fn constant(&mut self, into: Slot, of: Option<&str>, name: &str, is_lazy: bool) -> Expr {
        let ty = &self.body.slots[into].ty;
        let name = layout::const_name(name);
        let name = match of {
            Some(of) => format!("{}::{name}", layout::type_name(of)),
            None => name,
        };

        let is_text = matches!(ty, Type::Str | Type::Bytes);
        let place = Expr::Name(name);
        match (is_lazy, ty) {
            (false, _) if ty.is_plain() => place,
            (false, _) if is_text => {
                place.method(if *ty == Type::Str { "to_owned" } else { "to_vec" }, vec![])
            }
            (true, _) if ty.is_plain() => place.deref(),

            // What is not for every thread is reached through a function.
            (true, _) if !layout::abilities(self.program, ty, Home::Shared).send => {
                let clone = Expr::name("one").deref().deref().method("clone", vec![]);
                let params = vec!["one".to_owned()];
                place.method("with", vec![Expr::Closure { params, value: Box::new(clone) }])
            }
            _ => place.method("clone", vec![]),
        }
    }

    /// An object in the `__init__` of its class.
    fn object(&mut self, class: &str, parts: Vec<Expr>) -> Expr {
        let mut all = self.program.classes.iter().chain(&self.program.others);
        let Some(one) = all.find(|one| one.name.path == class) else {
            return self.no_rust("an object of a class of another file");
        };

        let names = one.fields.iter().map(|field| layout::field_name(&field.name));
        let fields = names.zip(parts).collect();
        if one.name.is_error {
            return Expr::Record { name: "Self".to_owned(), fields };
        }
        let name = layout::data_name(&one.name);
        Expr::call("Self::from", Expr::Record { name, fields })
    }

    /// One of an enum.
    fn variant(&mut self, of: &str, which: &str, parts: Vec<Expr>) -> Expr {
        let head = format!("{}::{}", layout::type_name(of), layout::variant_name(which));
        let mut all = self.program.enums.iter().chain(&self.program.other_enums);
        let variant = all.find(|one| one.name == of);
        let variant = variant.and_then(|one| one.variants.iter().find(|one| one.name == which));

        let fields = variant.map_or(&[][..], |one| &one.parts);
        if fields.is_empty() {
            return Expr::Name(head);
        }

        // An enum in itself has no size without a box.
        let parts =
            fields.iter().zip(parts).map(|(field, part)| match field.ty.key() == Some(of) {
                true => (field, Expr::call("Box::new", part)),
                false => (field, part),
            });
        if fields[0].name == "0" {
            let args = parts.map(|(_, part)| part).collect();
            return Expr::Call { function: head, args };
        }
        let fields = parts.map(|(field, part)| (layout::name(&field.name), part)).collect();
        Expr::Record { name: head, fields }
    }
}
