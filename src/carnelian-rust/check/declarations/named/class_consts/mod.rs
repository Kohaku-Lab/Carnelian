//! Constants that belong to a class or an enum.

mod scope;

pub use scope::inherit_consts;

use std::collections::{HashMap, HashSet};

use crate::check::checker::{Checker, Head};
use crate::check::declarations::named::fixed::not_fixed;
use crate::diagnostics::Kind;
use crate::program::{Const, Expr};
use crate::source::Span;
use crate::syntax::tree::{self, Item};
use crate::types::{short, Type};

impl Checker {
    /// Checks all class and enum constants in a module, parents before subclasses.
    pub fn all_class_constants(&mut self, items: &[Item]) {
        for item in items {
            if let Item::Enum(one) = item {
                self.class_constants(&one.name.text, &one.consts, &[], &one.variants, &one.methods);
            }
        }

        let mut classes: Vec<(usize, &tree::Class)> = items
            .iter()
            .filter_map(|item| match item {
                Item::Class(one) => Some((self.ancestor_depth(&one.name.text), one)),
                _ => None,
            })
            .collect();
        classes.sort_by_key(|(depth, _)| *depth);

        for (_, one) in &classes {
            self.class_constants(&one.name.text, &one.consts, &one.fields, &[], &one.methods);
        }

        for (_, one) in &classes {
            if let Some(parent) = self.parents.get(&one.name.text).cloned() {
                self.check_const_overrides(&one.name.text, &one.consts, &parent);
            }
        }
    }

    /// How many ancestor hops `class` has in `self.parents`.
    fn ancestor_depth(&self, class: &str) -> usize {
        let mut depth = 0;
        let mut here = self.parents.get(class);
        while let Some(parent) = here {
            depth += 1;
            if depth > self.parents.len() {
                break;
            }
            here = self.parents.get(parent);
        }
        depth
    }

    /// Checked constants declared on a class or an enum.
    pub fn consts_of(&self, owner: &str, written: &[tree::Const]) -> Vec<Const> {
        written
            .iter()
            .filter_map(|one| self.class_consts.get(&(owner.to_owned(), one.name.text.clone())))
            .cloned()
            .collect()
    }

    /// Reports when a class constant is passed as a keyword argument to a constructor.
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

    /// Reports when a program tries to assign to a class or enum constant.
    pub fn refused_class_const_write(&mut self, of: &str, name: &str, ty: &Type, span: Span) {
        let message = format!("`{name}` belongs to `{}` and never changes", short(of));
        let write = format!("{name}: {ty} = ...");
        self.wrong_type(span, message, "give each object its own", write);
    }

    /// Checks every `NAME = value` constant inside a class or an enum.
    pub fn class_constants(
        &mut self,
        owner: &str,
        written: &[tree::Const],
        fields: &[tree::Param],
        variants: &[tree::Variant],
        methods: &[tree::Function],
    ) {
        let mut seen = HashSet::new();
        let mut lowered_names: HashMap<String, String> = HashMap::new();
        for name in fields
            .iter()
            .map(|f| &f.name.text)
            .chain(variants.iter().map(|v| &v.name.text))
            .chain(methods.iter().map(|m| &m.name.text))
        {
            lowered_names.insert(name.to_lowercase(), name.clone());
        }

        for one in written {
            let name = &one.name;
            let is_taken = fields.iter().any(|f| f.name.text == name.text)
                || variants.iter().any(|v| v.name.text == name.text)
                || methods.iter().any(|m| m.name.text == name.text);
            if !seen.insert(name.text.as_str()) || is_taken {
                let message = format!("`{owner}` has another `{}`", name.text);
                self.wrong(Kind::Name, name.span, message);
                continue;
            }

            let value = self.check_class_const_value(owner, one);
            self.check_const_rust_name(owner, name, &value.ty, &mut lowered_names);

            let made = Const { name: name.text.clone(), value, span: name.span };
            self.class_consts.entry((owner.to_owned(), name.text.clone())).or_insert(made);
        }
    }

    /// Checks that overridden constants in a subclass keep the type from its ancestors.
    pub fn check_const_overrides(&mut self, owner: &str, written: &[tree::Const], parent: &str) {
        for one in written {
            let key = (owner.to_owned(), one.name.text.clone());
            let Some(ty) = self.class_consts.get(&key).map(|found| found.value.ty.clone()) else {
                continue;
            };
            if ty == Type::Broken {
                continue;
            }

            let mut above = Some(parent.to_owned());
            while let Some(class) = above {
                let key = (class.clone(), one.name.text.clone());
                if let Some(found) = self.class_consts.get(&key) {
                    let expected = &found.value.ty;

                    if *expected != Type::Broken && !expected.takes(&ty) {
                        let message = format!(
                            "`{}` is {expected} in `{}`, and `{owner}` gives it {ty}",
                            one.name.text,
                            short(&class),
                        );
                        self.wrong(Kind::Type, one.name.span, message);
                    }
                    break;
                }

                above = self.parents.get(&class).cloned();
            }
        }
    }

    /// Checks and folds the expression of a single class or enum constant.
    fn check_class_const_value(&mut self, owner: &str, one: &tree::Const) -> Expr {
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
            if !self.refused_class_const_ref(owner, &one.value, name.span.start) {
                let message = "a class constant is written out, or made of constants above it";
                self.wrong(Kind::Type, span, message);
            }
            return self.broken_at(name.span);
        }

        let value = self.value(&one.value);
        self.folded(value)
    }

    /// Checks that a container class constant's lowercased Rust method name does not collide.
    fn check_const_rust_name(
        &mut self,
        owner: &str,
        name: &tree::Name,
        ty: &Type,
        lowered_names: &mut HashMap<String, String>,
    ) {
        let is_made = !ty.is_plain() && !matches!(ty, Type::Str | Type::Bytes | Type::Broken);
        if !is_made {
            return;
        }

        let rust_name = name.text.to_lowercase();
        if let Some(other) = lowered_names.get(&rust_name) {
            let message = format!(
                "`{}` and `{other}` in `{owner}` would both be `{rust_name}` in Rust",
                name.text
            );
            self.wrong(Kind::Name, name.span, message);
            return;
        }
        lowered_names.insert(rust_name, name.text.clone());
    }
}

/// Example top-level annotation when a class constant's value has no inferable type.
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
