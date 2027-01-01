//! What a file takes from others, under its own names.

use crate::check::checker::Checker;
use crate::check::near::{Exports, Near};
use crate::diagnostics::Kind;
use crate::program::{is_public, Expr, ExprKind};
use crate::source::Span;
use crate::stdlib::ROOT;
use crate::syntax::tree::{Import, Imported, Origin};
use crate::types::{short, Type};

/// Where the values of other files stand, as far as this one can tell: behind everything.
const FAR: usize = usize::MAX / 2;

impl Checker {
    /// Rejects a write to a field of a standard library class.
    pub fn read_only_field(&mut self, field: &Expr, span: Span) -> bool {
        let ExprKind::Field { of, name } = &field.kind else { return false };
        let Type::Class(class, _) = of.ty.bare() else { return false };
        if class.path == Type::TEMPLATE {
            let message = format!("`Template.{name}` is read-only");
            self.wrong_type(span, message, "make a new template", "t\"...\"".to_owned());
            return true;
        }
        if !class.starts_with(ROOT) {
            return false;
        }

        let ty = short(class);
        let message = format!("`{ty}.{name}` is read-only");
        let replace = self.method_of(&of.ty, "replace");
        let object = self.own_source.text.get(of.span.start..of.span.end).unwrap_or("value");
        let write = if replace.is_some_and(|head| head.params.iter().any(|p| p.name == *name)) {
            format!("{object} = {object}.replace({name}=...)")
        } else {
            format!("{object} = {ty}(...)")
        };
        self.wrong_type(span, message, "make a new one", write);
        true
    }

    /// Notes the names that an import takes from another file.
    pub fn import_near(&mut self, import: &Import, near: &Near) {
        let Some(path) = near_path(import) else {
            return;
        };
        let span = import.path.last().map_or(Span::default(), |name| name.span);

        let exports = match near.get(&path) {
            Some(Ok(exports)) => exports,
            Some(Err(why)) => return self.wrong(Kind::Name, span, why.clone()),
            None => {
                let message = "nobody looked for this file".to_owned();
                return self.wrong(Kind::Name, span, message);
            }
        };

        self.knows(exports);
        for one in &import.names {
            // What is more than data is used like a type of any crate.
            let full = format!("{path}::{}", one.name.text);
            match import.is_own() && !exports.has(&full) {
                true => self.import(&Import { names: vec![one.clone()], ..import.clone() }),
                false => self.name_near(one, &path, exports),
            }
        }
    }

    /// Notes everything that another file says about its names. They all have a path before them.
    fn knows(&mut self, exports: &Exports) {
        let one = exports.clone();
        self.heads.extend(one.heads);
        self.methods.extend(one.methods);
        self.classes.extend(one.classes);
        self.copied.extend(one.copied);
        self.declared_eq.extend(one.declared_eq);
        self.open_classes.extend(one.open_classes);
        self.traits.extend(one.traits);
        self.kept.extend(one.kept);
        self.derived_traits.extend(one.derived_traits);

        self.parents.extend(one.parents);
        self.blueprints.extend(one.blueprints);
        self.near_types.extend(one.types);
        self.entering.extend(one.entering);
        self.errors.extend(one.errors);
        self.pythons.extend(one.pythons);
        self.enums.extend(one.enums);

        for (key, variants) in one.variants {
            if let Some((_, head)) =
                variants.first().filter(|(_, head)| head.gives.union().is_some())
            {
                self.note_union(&head.gives, Span::default());
            } else {
                self.variants.insert(key, variants);
            }
        }

        // A value of another file stands nowhere in this one.
        for (name, mut value) in one.consts {
            let at = FAR + self.consts.len();
            value.span = Span::new(at, at + 1);
            self.consts.entry(name).or_insert(value);
        }
        for (key, mut value) in one.class_consts {
            let at = FAR + self.consts.len() + self.class_consts.len() + 1;
            value.span = Span::new(at, at + 1);
            self.class_consts.entry(key).or_insert(value);
        }

        self.copied_types.extend(one.copied_types);
        self.asks_none.extend(one.asks_none);
    }

    /// Lets a name of this file mean what another file has under its own.
    fn name_near(&mut self, one: &Imported, path: &str, exports: &Exports) {
        let (name, own) = (&one.name, one.known_as());
        let full = format!("{path}::{}", name.text);

        if !exports.has(&full) {
            let all = exports.heads.keys().chain(exports.enums.keys()).chain(exports.consts.keys());
            let inside = format!("{path}::");
            let known = all.chain(exports.types.keys()).filter_map(|key| key.strip_prefix(&inside));
            let known: Vec<String> = known.map(str::to_owned).collect();

            let source = match path.strip_prefix(ROOT) {
                Some(rest) => format!("std{}", rest.replace("::", ".")),
                None => short(path).to_owned(),
            };
            let message = format!("`{source}` has no `{}`", name.text);
            if let Some(new) = crate::stdlib::replacement(path, &name.text) {
                return self.wrong_type(name.span, message, "use instead", new.to_owned());
            }
            let known = known.iter().map(String::as_str);
            return self.unknown(name.span, message, &name.text, known);
        }

        if !is_public(&name.text) {
            let message = format!("`{}` stays in its file, because it begins with `_`", name.text);
            return self.wrong(Kind::Name, name.span, message);
        }

        // A name stands for one thing.
        self.free_for_a_type(own);
        if !self.declared.insert(own.text.clone()) || self.taken.contains_key(&own.text) {
            let message = format!("there is another `{}` above", own.text);
            let write = format!("{} as Other", name.text);
            return self.wrong_type(own.span, message, "give it another name", write);
        }

        if let Some(ty) = exports.types.get(&full) {
            self.near_types.insert(own.text.clone(), ty.clone());
        }
        self.near.insert(own.text.clone(), full);
    }

    /// The name under which everything is known about what `name` means in this file.
    pub fn full(&self, name: &str) -> String {
        self.near.get(name).map_or(name, String::as_str).to_owned()
    }
}

/// The path to the file that an import is about, as Rust writes it.
pub fn near_path(import: &Import) -> Option<String> {
    let (start, count) = match import.origin {
        Origin::Rust if import.is_own() => ("", 0),
        Origin::Rust => return None,
        Origin::Std => (ROOT, 1),
        Origin::Near(above) => ("super", above + 1),
    };

    let up = std::iter::repeat_n(start, count);
    let path = import.path.iter().map(|name| name.text.as_str());
    Some(up.chain(path).collect::<Vec<&str>>().join("::"))
}
