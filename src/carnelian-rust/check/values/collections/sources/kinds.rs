//! The kinds of things that can be gone through.

use crate::check::checker::Checker;
use crate::check::values::collections::sources::Part;
use crate::diagnostics::Kind;
use crate::imports::Shape;
use crate::program::{Expr, ExprKind, Source};
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// What stands behind `in`, and what each item of it is.
    pub fn source(&mut self, source: &tree::Expr) -> (Source, Part) {
        self.item_source(source, false)
    }

    /// A spread also accepts a fixed tuple of like items in place of a collection.
    pub(super) fn item_source(&mut self, source: &tree::Expr, spread: bool) -> (Source, Part) {
        if let tree::ExprKind::Rescue { value, how } = &source.kind {
            if let Some(known) = self.rescued_source(value, how) {
                return known;
            }
        }
        if let Some(known) = self.known_source(source) {
            return known;
        }

        let input = self.iteration_input(source, None);
        match input {
            super::Input::Value(of, false) if spread && matches!(of.ty, Type::Tuple(_)) => {
                let list = self.tuple_list(of);
                self.source_value(source, list, false, None)
            }
            other => other.items(self, source, None),
        }
    }

    /// A source checked against a type hint and the caller's requirement on its items.
    pub(super) fn source_value(
        &mut self,
        source: &tree::Expr,
        mut of: Expr,
        is_wrong: bool,
        needs: Option<&str>,
    ) -> (Source, Part) {
        if self.is_reader(&of.ty) {
            of = self.lines_of(of, source);
        }

        if let Type::Iterator(one) = &of.ty {
            let ty = one.gives.clone();
            let part = Part::of(ty.clone(), &of);
            let fails = self.iteration_errors(source, &one.raises);
            self.change_by_call(&of, source.span);
            return (Source::Iter { of, ty, fails }, part);
        }

        let (made, part) = self.gone_through_as(of, needs);
        match made {
            Source::Rust { of, item: Shape::Fallible(item, error), ty, .. } => {
                let fails = match is_wrong {
                    true => None,
                    false => self.each_may_fail(source, &error),
                };
                (Source::Rust { of, item: *item, ty, fails }, part)
            }
            made => (made, part),
        }
    }

    /// The same for a function of the language that only gives something to go through.
    pub fn known_source(&mut self, source: &tree::Expr) -> Option<(Source, Part)> {
        if let tree::ExprKind::Call { callee, args } = &source.kind {
            let is_plain = args.iter().all(|arg| arg.name.is_none());
            let has_start = args.get(1).and_then(|arg| arg.name.as_ref());
            let has_start = has_start.is_some_and(|name| name.text == "start")
                && args.len() == 2
                && args[0].name.is_none();

            match &callee.kind {
                tree::ExprKind::Name(name) if self.builtin_named(name) == Some(Function::Zip) => {
                    return self.zip(args);
                }
                tree::ExprKind::Name(name) if has_start => {
                    if let Some(Function::Enumerate) = self.builtin_named(name) {
                        return Some(self.enumerate(source, args));
                    }
                }

                tree::ExprKind::Name(name) if is_plain => match self.builtin_named(name) {
                    Some(Function::Map) => return Some(self.applied(source, args, false)),
                    Some(Function::Filter) => return Some(self.applied(source, args, true)),
                    Some(Function::Range) => return Some(self.range(source, args)),
                    Some(Function::Enumerate) => return Some(self.enumerate(source, args)),
                    Some(Function::Reversed) => return Some(self.reversed(source, args)),
                    _ => {}
                },

                _ => {}
            }
        }
        None
    }

    /// The type of a name, or of something in it, before anything is made of that.
    pub(in crate::check::values) fn seen_type_of(&self, of: &tree::Expr) -> Option<Type> {
        match &of.kind {
            tree::ExprKind::Name(text) => {
                self.place_of(text, true).map(|place| self.narrowed(place).ty)
            }
            tree::ExprKind::Attribute { of, name } => {
                self.field_type(&self.seen_type_of(of)?, &name.text)
            }
            tree::ExprKind::Index { of, .. } => match self.seen_type_of(of)? {
                Type::List(item) | Type::Dict(_, item) => Some(*item),
                _ => None,
            },

            tree::ExprKind::Call { callee, args } => match (&callee.kind, args.as_slice()) {
                (tree::ExprKind::Name(name), [only])
                    if self.builtin_named(name) == Some(Function::Clone) =>
                {
                    self.seen_type_of(&only.value)
                }
                (tree::ExprKind::Name(name), _) => {
                    self.heads.get(&self.full(name)).map(|head| head.gives.clone())
                }

                (tree::ExprKind::Attribute { of, name }, _) => {
                    let ty = self.seen_type_of(of)?;
                    self.method_of(&ty, &name.text).map(|head| head.gives)
                }
                _ => None,
            },

            _ => None,
        }
    }

    /// A value whose items are gone through.
    fn gone_through_as(&mut self, of: Expr, needs: Option<&str>) -> (Source, Part) {
        if let Some((item, convert, ty)) = self.iteration(&of) {
            self.check_item_storage(&item, of.span);
            let owners = self.owners(&of);
            self.pin(&owners);

            let ty = ty.unwrap_or_else(|| {
                self.wrong(Kind::Type, of.span, "this iterator gives items of an unknown type");
                Type::Broken
            });

            let of = if convert {
                self.hands_on(&of, of.span.end);
                Expr { ty: of.ty.clone(), span: of.span, kind: ExprKind::Give(Box::new(of)) }
            } else {
                of
            };
            let part = Part::of(ty.clone(), &of);
            return (Source::Rust { of, item, ty, fails: None }, part);
        }

        if let Some(items) = self.special(&of, "__iter__", Vec::new(), of.span) {
            return self.gone_through_as(items, needs);
        }

        let part = match &of.ty {
            Type::List(item) => Part::of((**item).clone(), &of),
            Type::Dict(key, _) => {
                let part = Part::key((**key).clone(), &of);
                return (Source::Keys(of), part);
            }

            Type::Set(item) => {
                let part = Part::of((**item).clone(), &of);
                return (Source::Set(of), part);
            }
            Type::Str => return (Source::Chars(of), Part::new(Type::Str)),
            Type::Bytes => return self.bytes_source(of),

            Type::Broken => Part::new(Type::Broken),
            other => {
                let message = needs.map(str::to_owned).unwrap_or_else(|| {
                    format!("`for` goes through a list, a dict, a set or a str, not {other}")
                });
                self.wrong(Kind::Type, of.span, message);
                Part::new(Type::Broken)
            }
        };
        (Source::List(of), part)
    }

    /// Each byte read through an iterator is an integer of the project.
    fn bytes_source(&self, of: Expr) -> (Source, Part) {
        let integer = self.numbers.integer();
        (Source::Bytes(of, integer.clone()), Part::new(integer))
    }
}
