//! New things.

use crate::form::fixed::{limit, variant};
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Why};
use crate::homes::{From, Home};
use crate::layout;
use crate::program::{is_public, Class, Program};
use crate::steps::{Line, Make, Slot};
use crate::types::{is_of_project, Size, Type};

/// A literal keeps its integer width even after inlining into a generic call or receiver.
fn integer(n: i64, ty: &Type) -> Expr {
    let Type::Sized(size) = ty else { return Expr::Int(n) };
    signed(format!("{}_{}", n.unsigned_abs(), size.name()), n < 0)
}

/// Format the rounded value, not its source digits. The sign includes negative zero.
fn floating(n: f64, ty: &Type) -> Expr {
    let Type::Sized(Size::F32) = ty else { return Expr::Float(n) };
    let rounded = n as f32;
    signed(format!("{:?}_f32", rounded.abs()), rounded.is_sign_negative())
}

/// A minus is an operator so the Rust writer can group a method receiver correctly.
fn signed(digits: String, negative: bool) -> Expr {
    let value = Expr::Name(digits);
    if negative {
        Expr::Negate(Box::new(value))
    } else {
        value
    }
}

impl Plain<'_> {
    /// An object of a class without an `__init__` of its own.
    pub(super) fn new_object(&mut self, class: &str, args: Vec<Expr>, into: Option<Slot>) -> Expr {
        let mut all = self.program.classes.iter().chain(&self.program.others);
        let Some(one) = all.find(|one| one.name.path == class) else {
            let function = format!("{}::new", layout::type_name(class));
            return Expr::Call { function, args };
        };

        if is_of_project(class) {
            return record(self.program, one, layout::data_name(&one.name), args);
        }

        // It gets its first pointer right here where it needs one.
        let is_shared = into.is_some_and(|into| self.homes.kinds[into] == Home::Shared);
        let name = match is_shared && !one.name.is_error && is_public(&one.name) {
            true => {
                self.comes = From::Anyone;
                layout::handle_name(&one.name)
            }
            false => layout::data_name(&one.name),
        };
        let make = if one.ordered_fields() { "__from_fields" } else { "new" };
        Expr::Call { function: format!("{name}::{make}"), args }
    }

    /// Something new. Its parts are kept as the line says.
    pub(super) fn makes(&mut self, line: &Line, into: Slot, what: &Make) -> Expr {
        let ty = &self.body.slots[into].ty;
        self.comes = if matches!(what, Make::Const { .. }) { From::Anyone } else { From::New };
        let count = what.parts().len();
        let mut parts: Vec<Expr> = (0..count).map(|at| self.given(line, at)).collect();

        let made = match what {
            Make::Failed => self.exit_failed(),
            Make::Exception => self.exit_error(),
            Make::Int(number) => integer(*number, ty),
            Make::Limit(end) => limit(ty, *end),
            Make::BigInt(digits, base) => {
                let args = vec![Expr::Text(digits.clone()), Expr::Int(i64::from(*base))];
                Expr::Call { function: "carnelian_std::bigint::literal".to_owned(), args }
            }
            Make::Float(number) => floating(*number, ty),
            Make::Bool(value) => Expr::Bool(*value),
            Make::Nothing if *ty == Type::None => Expr::Unit,
            Make::Nothing => Expr::name("None"),

            Make::Text(text) if self.sources.letters.contains(&into) => {
                let letter = text.chars().next().expect("one character");
                return Expr::Name(format!("{letter:?}"));
            }
            Make::Text(text) => return self.literal(into, Expr::Text(text.clone())),
            Make::Written(span) => {
                let text = self.places.written(*span);
                return self.literal(into, Expr::Text(text));
            }
            Make::Bytes(all) => return self.literal(into, Expr::Bytes(all.clone())),

            Make::Const { of, name, lazy } => {
                return self.constant(into, of.as_deref(), name, (*lazy, None))
            }
            Make::Some(_) => Expr::call("Some", parts.remove(0)),
            Make::Tuple(_) => Expr::Tuple(parts),
            Make::List(_) if parts.is_empty() => Expr::NoItems,
            Make::List(items) => self.items(ty, items, parts),
            Make::Fixed(items) => self.items(ty, items, parts).as_array(),
            Make::Set(_) if parts.is_empty() => Expr::NoMembers,
            Make::Set(_) => Expr::Members(parts),
            Make::Dict(_) if parts.is_empty() => Expr::NoEntries,

            Make::Dict(_) => {
                let mut parts = parts.into_iter();
                let pair = std::iter::from_fn(|| Some((parts.next()?, parts.next()?)));
                Expr::Entries(pair.collect())
            }
            Make::Object { class, .. } => self.object(class, parts),
            Make::Variant { of, name, .. } => return variant(self.program, of, name, parts),
            Make::Closure { .. } => self.no_rust("a function here"),
        };
        self.kept(into, made)
    }

    /// The items of a list, each as one of the wider type of all.
    fn items(&self, ty: &Type, slots: &[Slot], parts: Vec<Expr>) -> Expr {
        let Type::List(item) = ty else { return Expr::Items(parts) };
        if item.bare().union().is_none() {
            return Expr::Items(parts);
        }

        let items = slots.iter().zip(parts).map(|(slot, part)| {
            let from = &self.body.slots[*slot].ty;
            if from == item.as_ref() {
                return part;
            }

            match (from, item.as_ref()) {
                (Type::Maybe(from), Type::Maybe(to)) => {
                    let inner = wider(from, to, Expr::name("one"));
                    let map = Expr::Closure { params: vec!["one".into()], value: Box::new(inner) };
                    part.method("map", vec![map])
                }
                (_, Type::Maybe(to)) => Expr::call("Some", wider(from, to, part)),
                (_, to) => wider(from, to, part),
            }
        });
        Expr::Items(items.collect())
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
    pub(super) fn constant(
        &mut self,
        into: Slot,
        of: Option<&str>,
        name: &str,
        (is_lazy, by): (bool, Option<Expr>),
    ) -> Expr {
        let ty = &self.body.slots[into].ty;
        let asked = by.zip(of).map(|(by, of)| {
            let by = Expr::call("crn::kin::ask", by.borrow());
            Expr::call(&layout::by_object(self.program, of, &layout::const_name(name)), by)
        });
        let name = layout::const_name(name);
        let name = match of {
            Some(of) => format!("{}::{name}", layout::owner_name(self.program, of)),
            None => name,
        };

        let is_text = matches!(ty, Type::Str | Type::Bytes);
        let for_all = layout::abilities(self.program, ty, Home::Shared).send;
        let place = match (asked, of.is_some() && is_lazy) {
            (Some(asked), _) => asked,
            (None, true) => Expr::Call { function: name, args: vec![] },
            (None, false) => Expr::Name(name),
        };
        if !matches!(self.homes.kinds[into], Home::View(_)) {
            self.note(self.span, ty.clone(), Why::Constant);
        }

        match (is_lazy, ty) {
            (false, _) if ty.is_plain() => place,
            (false, Type::Str) if matches!(self.homes.kinds[into], Home::View(_)) => place,
            (false, _) if is_text => {
                place.method(if *ty == Type::Str { "to_owned" } else { "to_vec" }, vec![])
            }
            (true, _) if ty.is_plain() => place.deref(),

            // A class has a function for each of its own.
            (true, _) if of.is_some() && !for_all => place,

            // What is not for every thread is reached through a function.
            (true, _) if !for_all => {
                let one = Expr::name("one");

                let clone = match self.program.needs.goes_to_python {
                    // One for Python hands on the object, and one for a thread what holds it.
                    true => Expr::call(&format!("<{}>::clone", layout::stored(ty)), one),
                    false => one.deref().deref().method("clone", vec![]),
                };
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

        let name = match one.name.is_error {
            true => "Self".to_owned(),
            false => layout::data_name(&one.name),
        };
        record(self.program, one, name, parts)
    }
}

/// The data of a class with a value for each field. What it has from the class above is one part of it.
fn record(program: &Program, class: &Class, name: String, mut values: Vec<Expr>) -> Expr {
    let names = class.fields.iter().map(|field| layout::field_name(&field.name));
    let mut names: Vec<String> = names.collect();
    let above = layout::parts_above(program, class);

    let mut part: Option<Expr> = None;
    let mut done = 0;
    for (at, (_, ty, count)) in above.iter().enumerate().rev() {
        let own = names.drain(..count - done).zip(values.drain(..count - done));
        let inner = part.take().map(|one| (above[at + 1].0.clone(), one));
        let fields = inner.into_iter().chain(own).collect();
        part = Some(Expr::Record { name: ty.clone(), fields });
        done = *count;
    }

    let inner = part.map(|one| (above[0].0.clone(), one));
    let fields = inner.into_iter().chain(names.into_iter().zip(values)).collect();
    Expr::Record { name, fields }
}

/// One of several types as one of more types.
fn wider(from: &Type, to: &Type, value: Expr) -> Expr {
    if from == to {
        return value;
    }
    let of = layout::rust(to, Home::Shared);
    let Some(old) = from.union() else {
        return Expr::call(&format!("{of}::{}", layout::variant_name(&from.tag())), value);
    };

    let was = layout::rust(from, Home::Shared);
    let arms = old.members.iter().map(|part| {
        let tag = layout::variant_name(&part.tag());
        format!("{was}::{tag}(value) => {of}::{tag}(value)")
    });
    let arms = arms.collect::<Vec<_>>().join(", ");
    Expr::Written(vec![Ok("match ".into()), Err(value), Ok(format!(" {{ {arms} }}"))])
}
