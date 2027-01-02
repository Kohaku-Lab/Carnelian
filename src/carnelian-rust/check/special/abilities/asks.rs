//! Which classes a program shows, compares or writes, also as a part of something else.

use std::collections::{BTreeSet, HashSet};

use crate::check::checker::Checker;
use crate::check::special::abilities::told_apart;
use crate::program::{is_public, Ask, Lacking, Param, Program};
use crate::source::Span;
use crate::stdlib::Direction;
use crate::types::{short, Type, TypeParam};

impl Checker {
    /// Notes that a line asks this of a value, and so of every object that this leads to.
    pub fn asks(&mut self, ty: &Type, ask: Ask, span: Span) {
        if ask == Ask::Compared {
            self.copies_when_compared(ty, span, &mut BTreeSet::new());
        }

        let mut seen = BTreeSet::new();
        self.asked_in(ty, ask, &mut seen);
        let classes =
            seen.into_iter().filter(|name| ask == Ask::Copied || self.heads.contains_key(name));
        let classes: Vec<_> = classes.collect();
        if classes.is_empty() {
            return;
        }

        let line = self.own_source.place(span.start).line;
        for name in classes {
            self.kinds.asked.wanted.entry((name, ask)).or_insert(line);
        }
    }

    /// Notes what the `__eq__` of a generic class copies, for each of them that `==` asks here.
    fn copies_when_compared(&mut self, ty: &Type, span: Span, seen: &mut BTreeSet<String>) {
        match ty.held() {
            Type::Maybe(item) | Type::List(item) | Type::Set(item) => {
                self.copies_when_compared(item, span, seen);
            }
            Type::Dict(_, item) => self.copies_when_compared(item, span, seen),
            Type::Tuple(parts) => {
                parts.iter().for_each(|part| self.copies_when_compared(part, span, seen));
            }

            Type::Class(name, args) if !args.is_empty() && seen.insert(told_apart(ty)) => {
                if self.says(name).equal {
                    let key = (Some(name.path.clone()), "__eq__".to_owned());
                    return self.copies_receiver(&key, args, span);
                }
                for field in self.asked_parts(ty, Ask::Compared) {
                    self.copies_when_compared(&self.inside(ty, &field.ty), span, seen);
                }
            }
            _ => {}
        }
    }

    /// Notes what a call may do with the type that it chose: write it as text, or compare two.
    pub fn note_bounds(&mut self, key: &(Option<String>, String), one: &TypeParam, ty: &Type) {
        let of = match key {
            (Some(class), name) if name == "__init__" => short(class),
            (_, name) => short(name),
        };

        let asked = || (of.to_owned(), ty.clone());
        if one.can.text {
            self.shown_args.insert(asked());
        }
        if one.can.equal || one.can.order || one.can.key {
            self.compared_args.insert(asked());
        }
    }

    /// Adds the classes and enums whose objects are asked when a value of `ty` is.
    fn asked_in(&self, ty: &Type, ask: Ask, seen: &mut BTreeSet<String>) {
        let ty = ty.held();
        match ty {
            Type::Maybe(item) | Type::List(item) | Type::Set(item) | Type::Distinct(_, item) => {
                self.asked_in(item, ask, seen);
            }
            Type::Dict(key, item) => {
                self.asked_in(key, ask, seen);
                self.asked_in(item, ask, seen);
            }
            Type::Tuple(parts) => parts.iter().for_each(|part| self.asked_in(part, ask, seen)),

            Type::Class(..) | Type::Enum(_) => {
                let name = ty.key().unwrap_or_default().to_owned();
                let is_left = self.errors.contains(&name) && ask != Ask::Copied;
                if is_left || self.answers(&name, ask) || !seen.insert(name) {
                    return;
                }
                for field in self.asked_parts(ty, ask) {
                    self.asked_in(&self.inside(ty, &field.ty), ask, seen);
                }
            }

            Type::Rust(one) if ask == Ask::Copied => {
                for part in self.apart_parts(one).unwrap_or_default() {
                    self.asked_in(part, ask, seen);
                }
            }
            Type::Any(name) if ask == Ask::Copied => {
                seen.insert(name.clone());
            }
            _ => {}
        }
    }

    /// Whether a class or an enum says itself how it does this.
    fn answers(&self, name: &str, ask: Ask) -> bool {
        let says = self.says(name);
        match ask {
            Ask::Shown => says.repr,
            Ask::Compared => says.equal,
            Ask::Written | Ask::Copied | Ask::Changed => false,
        }
    }

    /// The fields of a class, or the parts of an enum, that have to do it as well.
    fn asked_parts(&self, ty: &Type, ask: Ask) -> Vec<Param> {
        let name = ty.key().unwrap_or_default();
        let fields = self.heads.get(name).into_iter().flat_map(|head| &head.params);
        let heads = self.variants.get(name).into_iter().flatten();
        let parts = heads.flat_map(|(_, head)| &head.params);
        let all = fields.chain(parts);
        all.filter(|one| ask != Ask::Written || is_public(&one.name)).cloned().collect()
    }

    /// Notes for each class of this file with one above it what its fields lead to, or which of them cannot do it.
    pub fn note_asks(&mut self, program: &Program) {
        // Python shows and compares an object with everything in it.
        for class in program.classes.iter().filter(|one| one.is_python && !one.is_error) {
            for field in &class.fields {
                self.asks(&field.ty, Ask::Shown, class.span);
                self.asks(&field.ty, Ask::Compared, class.span);
            }
            let ty = Type::Class(class.name.clone(), Vec::new());
            self.asks(&ty, Ask::Copied, class.span);
        }
        self.note_copies(program);

        for class in program.classes.iter().filter(|one| one.parent.is_some() && !one.is_error) {
            let ty = Type::Class(class.name.clone(), Vec::new());
            let name = &class.name.path;
            let above = class.parent.as_ref().and_then(|of| self.heads.get(of));

            let above: HashSet<String> = above
                .into_iter()
                .flat_map(|head| &head.params)
                .map(|one| one.name.clone())
                .collect();
            for ask in Ask::BELOW {
                if self.answers(name, ask) {
                    continue;
                }

                let parts = self.asked_parts(&ty, ask);
                let own = parts.iter().filter(|one| !above.contains(&one.name));
                for field in own {
                    if !self.can_do(&field.ty, ask) {
                        self.kinds.asked.lacking.push(Lacking {
                            class: name.clone(),
                            field: field.name.clone(),
                            ask,
                            span: field.span.unwrap_or(class.span),
                        });
                    }
                }

                let mut seen = BTreeSet::new();
                self.asked_in(&ty, ask, &mut seen);
                seen.remove(name);
                self.kinds.asked.leads.insert((name.clone(), ask), seen);
            }
        }
    }

    /// Notes the same for a copy of anything in this file, as Rust has it only for what can be copied.
    fn note_copies(&mut self, program: &Program) {
        let classes = program.classes.iter();
        let classes = classes.map(|one| (Type::Class(one.name.clone(), Vec::new()), one.span));
        let enums = program.enums.iter().map(|one| (one.ty.clone(), one.span));

        for (ty, span) in classes.chain(enums) {
            let name = ty.key().unwrap_or_default().to_owned();
            let above = program.classes.iter().find(|one| one.name.path == name);
            let above = above.and_then(|one| self.heads.get(one.parent.as_ref()?));
            let above: HashSet<String> = above
                .into_iter()
                .flat_map(|head| &head.params)
                .map(|one| one.name.clone())
                .collect();

            for field in self.asked_parts(&ty, Ask::Copied) {
                if !above.contains(&field.name) && !self.can_do(&field.ty, Ask::Copied) {
                    self.kinds.asked.lacking.push(Lacking {
                        class: name.clone(),
                        field: field.name.clone(),
                        ask: Ask::Copied,
                        span: field.span.unwrap_or(span),
                    });
                }
            }

            let mut seen = BTreeSet::new();
            self.asked_in(&ty, Ask::Copied, &mut seen);
            seen.remove(&name);
            self.kinds.asked.leads.insert((name, Ask::Copied), seen);
        }
    }

    /// Whether a value of this type can do it.
    fn can_do(&mut self, ty: &Type, ask: Ask) -> bool {
        match ask {
            Ask::Shown => self.can_show(ty),
            Ask::Compared => self.has_equal(ty),
            Ask::Written => self.can_record(ty, Direction::ToJson),
            Ask::Changed => true,

            Ask::Copied => {
                self.without_apart(ty).is_none()
                    && !ty.has(&|part| match part {
                        Type::Function(one) => !one.is_copied(),
                        Type::Iterator(_) => true,
                        _ => false,
                    })
            }
        }
    }
}
