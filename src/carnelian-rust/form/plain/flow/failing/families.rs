//! Conversions between concrete failures and the language's open error families.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Module, StmtKind};
use crate::homes::Home;
use crate::layout;
use crate::steps::Slot;
use crate::types::builtins::{family, ROOT_ERROR};
use crate::types::Type;

impl Plain<'_> {
    /// Remember the concrete types for tests that leave the original payload in place.
    pub fn keep_open_errors(&mut self, number: usize, handlers: &[crate::steps::Caught]) {
        let all = handlers.iter().flat_map(|one| &one.concrete);
        for (name, ty) in all {
            if let Some([item]) = ty.alternatives() {
                let rust = layout::rust(item, Home::Own);
                self.payloads.shared.entry(number).or_default().insert(name.clone(), rust);
            }
        }
    }

    /// The inner type of a failure that a handler views through the shared carrier.
    pub fn borrowed_payload(&self, number: usize, name: &str) -> Option<&str> {
        self.payloads.shared.get(&number)?.get(name).map(String::as_str)
    }

    /// The test for the next candidate handler, keeping a shared carrier in its original form.
    pub fn matches_handler(
        &mut self,
        number: usize,
        error: &str,
        name: &str,
        subject: Expr,
    ) -> Expr {
        let ty = self.errors.type_of(self.program, name);
        if family(error).is_none() {
            return Expr::call(&format!("{ty}::try_from"), subject);
        }
        if let Some(payload) = self.borrowed_payload(number, name) {
            return self.select_error(error, name, payload, subject);
        }
        self.try_error(name, &ty, subject)
    }

    /// A test of the payload's actual type that leaves its carrier intact.
    pub fn select_error(&self, source: &str, name: &str, ty: &str, subject: Expr) -> Expr {
        let mut found = subject.method(&format!("select::<{ty}>"), vec![]);
        for child in self.children_of(name) {
            let get = format!("|e| e.select::<{child}>()");
            found = found.method("or_else", vec![Expr::name(&get)]);
        }
        if source == ROOT_ERROR {
            return found;
        }
        found.method("map", vec![Expr::name("crn::Exception::from")])
    }

    /// A field selection or mutation through the concrete type established by a test.
    pub fn proved_error(&mut self, root: Slot, into: Slot) -> StmtKind {
        let target = &self.body.slots[into].ty;
        let ty = layout::rust(target, Home::Own);
        let of = self.inside(root);
        let changing = matches!(self.homes.kinds[into], Home::Change(_)) || self.changing[into];

        if let Some(base) = target.key() {
            let parent = !self.children_of(base).is_empty();
            if changing && parent {
                let name = self.names.of(into).to_owned();
                self.payloads.projected.insert(into);
                let value = Some(Expr::BorrowMut(Box::new(of)));
                return StmtKind::Let { mutable: false, name, ty: None, value };
            }

            if !changing && (parent || self.replaces(base)) {
                let copy = of.method("clone", vec![]);
                let value = self.try_error(base, &ty, copy).method("unwrap", vec![]);
                let value = match self.homes.kinds[into] {
                    Home::View(_) => value.borrow(),
                    _ => value,
                };
                return self.fill(into, value);
            }
        }

        let get = if changing { "downcast_mut" } else { "downcast_ref" };
        let part = of.method(&format!("{get}::<{ty}>"), vec![]).method("unwrap", vec![]);
        if changing {
            let name = self.names.of(into).to_owned();
            return StmtKind::Let { mutable: false, name, ty: None, value: Some(part) };
        }
        let value = self.part(into, part);
        self.fill(into, value)
    }

    /// A field of one concrete class, or one exposed by every possible error payload.
    pub fn read_field(&mut self, into: Slot, root: Slot, name: &str) -> Expr {
        let source = &self.body.slots[root].ty;
        if self.payloads.projected.contains(&root) || source.alternatives().is_some() {
            let field = self.projected_field(root, name, false);
            return self.part(into, field);
        }

        let value = self.inside(root);
        if source.error_family().is_some() {
            return self.part(into, value.method("message", vec![]));
        }
        let field = self.field(root, name);
        self.at_place(into, Expr::Field { of: Box::new(value), name: field })
    }

    /// A failure crossing the boundary of a family, preserving its original concrete type.
    pub fn as_above(&self, error: &str, above: &str, value: Expr) -> Expr {
        if error == above {
            return value;
        }
        let ty = self.errors.type_of(self.program, above);
        if family(above).is_none() || family(error).is_some() {
            return Expr::call(&format!("{ty}::from"), value);
        }

        let inner = self.program.error_family(error).unwrap_or("Exception");
        let value = if error == "ParseError" { self.shared_parse(value) } else { value };
        let wrapped = Expr::call(&format!("crn::{inner}::wrap"), value);
        if above == ROOT_ERROR && inner != "Exception" {
            return Expr::call("crn::Exception::from", wrapped);
        }
        wrapped
    }

    /// A parse failure with the same identity in every file of the program.
    fn shared_parse(&self, value: Expr) -> Expr {
        let prior = match self.program.needs.parse_history {
            true => "parsed.__prior",
            false => "Vec::new()",
        };
        let shared =
            format!("carnelian_std::Parsed {{ message: parsed.message, __prior: {prior} }}");
        bind("parsed", value, &shared)
    }

    /// Ask an open failure for a concrete error, retaining the original on a mismatch.
    pub fn try_error(&mut self, below: &str, ty: &str, value: Expr) -> Expr {
        if family(below).is_some() {
            return Expr::call(&format!("{ty}::try_from"), value);
        }
        if below == "ParseError" {
            self.needs(Helper::ParseError);
            let history = self.program.needs.parse_history;
            let local = Module::parse_error(self.program.parse_path(), "parsed", history);
            let get = format!("error.recover::<carnelian_std::Parsed>().map(|parsed| {local})");
            return bind("error", value, &get);
        }

        let types = self.program.classes.iter().chain(&self.program.others);
        if !types.into_iter().any(|one| one.name.path == below) {
            return value.method(&format!("downcast::<{ty}>"), Vec::new());
        }

        let convert = |child: &str| match self.replaces(below) {
            true => format!("recover_with::<{child}>({child}::__set_cause)"),
            false => format!("recover::<{child}>()"),
        };
        let mut text = format!("failure.{}", convert(ty));
        for child in self.children_of(below) {
            text += &format!(".or_else(|e| e.{}.map({ty}::from))", convert(&child));
        }
        bind("failure", value, &text)
    }

    /// Whether a cause supplied on the carrier must be applied to the original error.
    fn replaces(&self, name: &str) -> bool {
        self.program.causes.cleared.contains(name)
            && self.program.causes.caused.contains(name)
            && self.program.causes.local.contains_key(name)
    }

    /// Concrete failures that may arrive bearing their own name, not that of their parent.
    pub(super) fn children_of(&self, base: &str) -> Vec<String> {
        let all = self.program.classes.iter().chain(&self.program.others);
        let below = |one: &&crate::program::Class| {
            let open = |name: &&str| self.program.open_errors.contains(*name);
            one.is_error && self.program.above(one).take_while(open).any(|name| name == base)
        };
        all.filter(below).map(|one| layout::data_name(&one.name)).collect()
    }

    /// The same error under a wider or narrower type, including a concrete error from Rust.
    pub fn error_conversion(&mut self, value: Expr, from: &Type, to: &Type) -> Option<Expr> {
        let target = to.key().unwrap_or_default();
        let source: &str = match from {
            Type::Class(class, _) if class.is_error => &class.path,
            Type::Rust(one) if to.error_family().is_some() => match one.path.as_str() {
                "crn::ParseError" => "ParseError",
                "std::io::Error" => "IoError",
                _ => &one.path,
            },
            _ => return None,
        };

        if !target.is_empty() && self.program.is_below(source, target) {
            return Some(self.as_above(source, target, value));
        }
        Some(self.narrowed_failure(value, from, to))
    }

    /// A narrower type proved by the arm or condition leading to this value.
    pub fn narrowed_failure(&mut self, value: Expr, source: &Type, target: &Type) -> Expr {
        let ty = layout::rust(target, Home::Own);
        let name = target.key().unwrap_or(&ty);
        if source.error_family().is_none() || target.error_family().is_some() {
            let convert = format!("{ty}::try_from");
            return Expr::call(&convert, value).method("unwrap", vec![]);
        }

        if ty == "crn::ParseError" {
            self.needs(Helper::ParseError);
            let history = self.program.needs.parse_history;
            let local = Module::parse_error(self.program.parse_path(), "parsed", history);
            let read = value.method("downcast_ref::<carnelian_std::Parsed>", Vec::new());
            let parsed = read.method("unwrap", vec![]).method("clone", vec![]);
            return bind("parsed", parsed, &local);
        }

        self.try_error(name, &ty, value).method("unwrap", vec![])
    }

    /// A runtime type question about an error rather than a regular reference class.
    pub fn tests_failure(&self, value: Expr, source: &Type, target: &Type) -> Expr {
        let ty = layout::rust(target, Home::Own);
        if source.error_family().is_none() {
            let copy = value.method("clone", vec![]);
            return Expr::call(&format!("{ty}::try_from"), copy).method("is_ok", vec![]);
        }
        if let Some((name, _)) = target.error_family() {
            return bind("failure", value, &format!("failure.family() == {name:?}"));
        }

        let ty = if ty == "crn::ParseError" { "carnelian_std::Parsed" } else { ty.as_str() };
        let children = target.key().map(|key| self.children_of(key)).unwrap_or_default();
        if children.is_empty() {
            return value.method(&format!("is::<{ty}>"), Vec::new());
        }
        let mut test = format!("failure.is::<{ty}>()");
        for child in children {
            test += &format!(" || failure.is::<{child}>()");
        }
        bind("failure", value, &test)
    }
}

/// A single evaluation with a name local to the conversion.
pub(super) fn bind(name: &str, value: Expr, body: &str) -> Expr {
    let (prefix, value) = match value {
        Expr::Borrow(inner) => ("&", *inner),
        value => ("", value),
    };
    Expr::Written(vec![
        Ok(format!("{{ let {name} = {prefix}")),
        Err(value),
        Ok(format!("; {body} }}")),
    ])
}
