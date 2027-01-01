//! Generic classes that lead to themselves with a larger type each time, so that there is no last one.

use std::cell::RefCell;
use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Param;
use crate::syntax::tree::{self, Item};
use crate::types::{short, Type};

/// An open type of a class: its class and its place there.
type Open = (String, usize);

/// Where an open type goes by a field: to one of another class, and whether something is around it there.
struct Goes {
    to: Open,
    is_larger: bool,
    /// The type that has it.
    by: Type,
}

impl Checker {
    /// Refuses each field by which the open type of a class comes back to it with more around it.
    pub fn refuse_growing(&mut self, module: &tree::Module) {
        for item in &module.items {
            let Item::Class(class) = item else { continue };
            let name = &class.name.text;
            let Some(head) = self.heads.get(name) else { continue };

            let wrong = head.params.iter().find_map(|field| {
                let mut all = (0..head.generics.len()).map(|at| (name.clone(), at));
                let by = all.find_map(|open| {
                    let goes = self.goes_by(&open, field);
                    let grows = |one: &Goes| one.is_larger && self.goes_round_to(&one.to, &open);
                    goes.into_iter().find(grows).map(|one| one.by)
                })?;
                growing(name, field, &by)
            });
            self.found.extend(wrong);
        }
    }

    /// Whether one open type goes to another one, by any number of fields.
    fn goes_round_to(&self, from: &Open, to: &Open) -> bool {
        let mut open = vec![from.clone()];
        let mut seen = BTreeSet::from([from.clone()]);

        while let Some(one) = open.pop() {
            if one == *to {
                return true;
            }
            let fields = self.heads.get(&one.0).into_iter().flat_map(|head| &head.params);
            let next = fields.flat_map(|field| self.goes_by(&one, field)).map(|goes| goes.to);
            open.extend(next.filter(|one| seen.insert(one.clone())));
        }
        false
    }

    /// The open types of other classes that get this one by a field.
    fn goes_by(&self, (class, at): &Open, field: &Param) -> Vec<Goes> {
        let param = self.heads.get(class).and_then(|head| head.generics.get(*at));
        let Some(param) = param else { return Vec::new() };
        let is_it = |ty: &Type| matches!(ty, Type::Param(one) if one.name == param.name);
        let found = RefCell::new(Vec::new());

        field.ty.has(&|part| {
            if let Type::Class(name, args) = part {
                let args = args.iter().enumerate().filter(|(_, arg)| arg.has(&is_it));
                found.borrow_mut().extend(args.map(|(to, arg)| Goes {
                    to: (name.path.clone(), to),
                    is_larger: !is_it(arg),
                    by: part.clone(),
                }));
            }
            false
        });

        found.into_inner()
    }
}

/// What is wrong with such a field, and a type that has an end.
fn growing(name: &str, field: &Param, by: &Type) -> Option<Diagnostic> {
    let message = format!(
        "`{}` leads back to itself by {by}, with a larger type each time and without end",
        short(name)
    );
    let wrong = Diagnostic::new(Kind::Type, field.span?, message);
    Some(wrong.or("leave the open type as it is", as_it_is(by).to_string()))
}

/// A class with each open type alone in its place, without what is around it.
fn as_it_is(ty: &Type) -> Type {
    let Type::Class(name, args) = ty else { return ty.clone() };
    let args = args.iter().map(|arg| {
        let open = RefCell::new(None);
        arg.has(&|part| {
            let is_open = matches!(part, Type::Param(_));
            if is_open {
                open.borrow_mut().get_or_insert_with(|| part.clone());
            }
            is_open
        });
        open.into_inner().unwrap_or_else(|| arg.clone())
    });

    Type::Class(name.clone(), args.collect())
}
