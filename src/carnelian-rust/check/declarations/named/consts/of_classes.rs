//! Constants that belong to a class or an enum.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::named::consts::fixed::not_fixed;
use crate::diagnostics::Kind;
use crate::program::{Const, Expr};
use crate::source::Span;
use crate::syntax::tree::{self, Item};
use crate::types::{short, Type};

impl Checker {
    /// Checks the constants of all classes and enums, those of a class after the ones above it.
    pub fn all_class_constants(&mut self, items: &[Item]) {
        let mut classes = Vec::new();
        for item in items {
            match item {
                Item::Enum(one) => {
                    let variants = one.variants.iter().map(|variant| &variant.name);
                    let others = variants.chain(one.methods.iter().map(|method| &method.name));
                    self.class_constants(&one.name.text, &one.consts, others);
                }
                Item::Class(one) => classes.push(one),
                _ => {}
            }
        }

        classes.sort_by_key(|one| self.classes_above(&one.name.text).count());
        for one in classes {
            let fields = one.fields.iter().map(|field| &field.name);
            let others = fields.chain(one.methods.iter().map(|method| &method.name));
            self.class_constants(&one.name.text, &one.consts, others);
        }
    }

    /// The constants of a class or an enum, once they were checked.
    pub fn consts_of(&self, owner: &str, written: &[tree::Const]) -> Vec<Const> {
        let keys = written.iter().map(|one| (owner.to_owned(), one.name.text.clone()));
        keys.filter_map(|key| self.class_consts.get(&key).cloned()).collect()
    }

    /// Says that a call gives a constant of the class as if it were a field.
    pub fn refused_class_const_arg(
        &mut self,
        class: &str,
        function: &str,
        head: &Head,
        name: &tree::Name,
    ) -> bool {
        let key = (class.to_owned(), name.text.clone());
        let Some(one) = head.is_class.then(|| self.class_consts.get(&key)).flatten() else {
            return false;
        };

        let message =
            format!("`{}` belongs to `{function}`, and is no field of each object", name.text);
        let write = format!("{}: {} = ...", name.text, one.value.ty);
        self.wrong_type(name.span, message, "give each object its own", write);
        true
    }

    /// Says that a line changes a constant of a class or an enum.
    pub fn refused_class_const_write(&mut self, of: &str, name: &str, ty: &Type, span: Span) {
        let message = format!("`{name}` belongs to `{}` and never changes", short(of));
        let write = format!("{name}: {ty} = ...");
        self.wrong_type(span, message, "give each object its own", write);
    }

    /// Says that a method names a constant of its class without `self`.
    pub fn refused_method_const_name(&mut self, name: &str, span: Span) -> bool {
        let Some(class) = self.at.0.clone() else {
            return false;
        };
        if !self.class_consts.contains_key(&(class.clone(), name.to_owned())) {
            return false;
        }

        let message = format!("`{name}` is a constant of `{}`", short(&class));
        self.wrong_type(span, message, "read it from the object", format!("self.{name}"));
        true
    }

    /// Checks the constants of one class or enum. `others` are the names of what else it has.
    fn class_constants<'a>(
        &mut self,
        owner: &str,
        written: &'a [tree::Const],
        others: impl Iterator<Item = &'a tree::Name>,
    ) {
        let mut names: Vec<&str> = others.map(|name| name.text.as_str()).collect();
        let mut functions = names.clone();

        for one in written {
            let name = &one.name;
            if names.contains(&name.text.as_str()) {
                let message = format!("`{owner}` has another `{}`", name.text);
                self.wrong(Kind::Name, name.span, message);
                continue;
            }
            names.push(&name.text);

            let value = self.class_const_value(one);
            self.keeps_type_above(owner, name, &value.ty);

            // Rust makes one that is no plain value in a function, whose name is in small letters.
            let is_plain = matches!(value.ty, Type::Str | Type::Bytes | Type::Broken);
            if !is_plain && !value.ty.is_plain() {
                self.is_free_in_rust(owner, name, &functions);
                functions.push(&name.text);
            }

            let made = Const { name: name.text.clone(), value, span: name.span };
            self.class_consts.insert((owner.to_owned(), name.text.clone()), made);
        }
    }

    /// Checks that a constant has the type that the nearest class above gives it.
    fn keeps_type_above(&mut self, owner: &str, name: &tree::Name, ty: &Type) {
        let nearest = self.classes_above(owner).find_map(|class| {
            let one = self.class_consts.get(&(class.clone(), name.text.clone()))?;
            Some((short(class), &one.value.ty))
        });

        if let Some((class, above)) = nearest.filter(|(_, above)| !above.takes(ty)) {
            let message =
                format!("`{}` is {above} in `{class}`, and `{owner}` gives it {ty}", name.text);
            self.wrong(Kind::Type, name.span, message);
        }
    }

    /// The value of one constant.
    fn class_const_value(&mut self, one: &tree::Const) -> Expr {
        let name = &one.name;
        if let Some(example) = empty_const_example(&one.value) {
            let message = format!("nothing says what `{}` holds here", name.text);
            let write = format!("{}: {example}", name.text);
            self.wrong_type(one.value.span, message, "put it at the top of the file", write);
            return self.broken_at(name.span);
        }

        let fixed = not_fixed(&one.value, &|word| self.is_const(word), &|word| {
            self.is_made_of_fields(word)
        });
        if let Some(span) = fixed {
            if !self.is_said(span) {
                let message = "a class constant is written out, or made of constants above it";
                self.wrong(Kind::Type, span, message);
            }
            return self.broken_at(name.span);
        }

        let value = self.value(&one.value);
        self.folded(value)
    }

    /// Checks that the function for a constant has a name of its own in Rust.
    fn is_free_in_rust(&mut self, owner: &str, name: &tree::Name, functions: &[&str]) {
        let small = name.text.to_lowercase();
        if let Some(other) = functions.iter().find(|other| other.to_lowercase() == small) {
            let both = format!("`{}` and `{other}` in `{owner}`", name.text);
            let message = format!("{both} would both be `{small}` in Rust");
            self.wrong(Kind::Name, name.span, message);
        }
    }
}

/// How a value that does not say what it holds is written at the top of the file.
fn empty_const_example(value: &tree::Expr) -> Option<&'static str> {
    match &value.kind {
        tree::ExprKind::List(items) if items.is_empty() => Some("list[str] = []"),
        tree::ExprKind::Dict(entries) if entries.is_empty() => Some("dict[str, int] = {}"),
        tree::ExprKind::None => Some("int | None = None"),
        tree::ExprKind::Call { callee, args }
            if args.is_empty()
                && matches!(&callee.kind, tree::ExprKind::Name(word) if word == "set") =>
        {
            Some("set[int] = set()")
        }
        _ => None,
    }
}
