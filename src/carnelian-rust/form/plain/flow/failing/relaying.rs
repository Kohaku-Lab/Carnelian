//! The receiving type for each member of a rethrown error family.

use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, StmtKind};
use crate::homes::Home;
use crate::layout;
use crate::program::Exit;
use crate::types::builtins::{family, ROOT_ERROR};
use crate::types::Type;

impl Plain<'_> {
    /// The carrier type used for a particular destination, or none for an owned payload.
    fn receives(&self, exit: Exit, error: &str) -> Option<String> {
        let names = match exit {
            Exit::Try(number) => self.caught.get(&number)?.clone(),
            Exit::Caller => match &self.raises.several {
                Some(function) => self.cases_of(function).into_iter().map(|(key, _)| key).collect(),
                None => self.raises.only.iter().cloned().collect(),
            },
        };

        let name = names.into_iter().find(|name| self.program.is_below(error, name))?;
        if let Exit::Try(number) = exit {
            if self.borrowed_payload(number, &name).is_some() {
                return Some(ROOT_ERROR.to_owned());
            }
        }
        family(&name).map(|_| name)
    }

    /// A carrier reaching a typed handler, including any narrower handlers before it.
    fn forward(&mut self, exit: Exit, name: &str, target: &str, value: Expr) -> StmtKind {
        let value = if target == ROOT_ERROR {
            value
        } else {
            let ty = self.errors.type_of(self.program, target);
            self.try_error(target, &ty, value).method("unwrap", Vec::new())
        };
        if let Exit::Try(number) = exit {
            return self.sends_carrier(number, name, target, value);
        }
        self.sends(target, value, exit)
    }

    /// The name of a native type in this module, including a renamed crate import.
    fn payload_name<'a>(&'a self, ty: &'a Type, rust: &'a str) -> &'a str {
        let Type::Rust(one) = ty else { return ty.key().unwrap_or(rust) };
        let mut names = self.program.imports.iter();
        names.find(|(_, path)| **path == one.path).map_or(rust, |(name, _)| name.as_str())
    }

    /// A rethrow goes to the same destination with or without a binding or a replacement cause.
    pub fn relay_family(&mut self, types: &[Type], value: Expr, exit: Exit) -> StmtKind {
        let mut next = StmtKind::Value(Expr::name("unreachable!()"));
        for (index, ty) in types.iter().enumerate().rev() {
            let rust = layout::rust(ty, Home::Own);
            let name = match &*rust {
                "crn::ParseError" => "ParseError",
                "std::io::Error" => "IoError",
                _ => self.payload_name(ty, &rust),
            };

            let name = name.to_owned();
            let name = name.as_str();
            let target = self.receives(exit, name);
            if let ([_], Some(to)) = (types, &target) {
                return self.forward(exit, name, to, value);
            }

            let subject = if index == 0 { value.clone() } else { Expr::name("error") };
            let found = Expr::name("error");
            let (subject, send) = match target {
                Some(to) if family(name).is_none() => {
                    let ty = if name == "ParseError" { "carnelian_std::Parsed" } else { &rust };
                    let test = self.select_error(ROOT_ERROR, name, ty, subject);
                    (test, self.forward(exit, name, &to, found))
                }
                _ => (self.try_error(name, &rust, subject), self.sends(name, found, exit)),
            };

            let arm = |pattern: &str, kind: StmtKind| Arm {
                pattern: pattern.into(),
                guard: None,
                body: vec![self.at_hand(kind)],
            };
            let otherwise = if index + 1 == types.len() { "Err(_)" } else { "Err(error)" };
            let arms = vec![arm("Ok(error)", send), arm(otherwise, next)];
            next = StmtKind::Match { takes: None, subject, arms, at: None };
        }
        next
    }
}
