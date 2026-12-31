//! The kinds of things that can be gone through.

use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::check::values::collections::sources::Part;
use crate::diagnostics::Kind;
use crate::imports::Shape;
use crate::program::{Expr, ExprKind, Source};
use crate::syntax::{tree, write_value};
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// What stands behind `in`, and what each item of it is.
    pub fn source(&mut self, source: &tree::Expr) -> (Source, Part) {
        if let tree::ExprKind::Rescue { value, how } = &source.kind {
            if let Some(known) = self.rescued_source(value, how) {
                return known;
            }
        }
        if let Some(known) = self.known_source(source) {
            return known;
        }

        self.source_value(source, None, None)
    }

    /// A source checked against a type hint and the caller's requirement on its items.
    pub fn source_value(
        &mut self,
        source: &tree::Expr,
        wanted: Option<&Type>,
        needs: Option<&str>,
    ) -> (Source, Part) {
        self.is_source = true;
        let found = self.found.len();
        let preparing = std::mem::take(&mut self.acquiring);
        let mut of = self.value_as(source, wanted);
        self.acquiring = preparing;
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
        let is_wrong = self.found.len() > found;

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
                    Some(Function::Zip) if args.len() > 1 => return Some(self.zip(args)),
                    _ => {}
                },

                tree::ExprKind::Attribute { of, name } if args.is_empty() => {
                    let is_view = ["items", "keys", "values"].contains(&name.text.as_str());
                    if is_view && !self.is_in_class(of, &name.text) {
                        return Some(self.view(of, name, source));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Whether `of.name` may be a method of the program.
    fn is_in_class(&self, of: &tree::Expr, name: &str) -> bool {
        let is_dict = matches!(self.seen_type_of(of), Some(Type::Dict(..)));
        !is_dict && self.methods.keys().any(|(_, method)| method == name)
    }

    /// The type of a name, or of something in it, before anything is made of that.
    pub(in crate::check::values) fn seen_type_of(&self, of: &tree::Expr) -> Option<Type> {
        match &of.kind {
            tree::ExprKind::Name(text) => self.place_of(text, true).map(|place| place.ty),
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
            Type::Bytes => return (Source::Bytes(of), Part::new(Type::Int)),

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

    /// `of.keys()`, `of.values()` or `of.items()`.
    fn view(&mut self, of: &tree::Expr, name: &tree::Name, call: &tree::Expr) -> (Source, Part) {
        let of = self.value(of);
        if let Type::Rust(_) = of.ty {
            let (kind, ty) = self.call_on_rust(
                of,
                name,
                Written { args: &[], brackets: None, wanted: None, call },
            );
            return self.gone_through_as(Expr { kind, ty, span: call.span }, None);
        }

        let Type::Dict(key, value) = of.ty.clone() else {
            self.no_attribute(&of, name);
            return (Source::List(of), Part::new(Type::Broken));
        };

        let (keys, values) = (Part::key(*key, &of), Part::of(*value, &of));
        match name.text.as_str() {
            "keys" => (Source::Keys(of), keys),
            "values" => (Source::Values(of), values),
            _ => (Source::Items(of), Part::Several(vec![keys, values])),
        }
    }

    /// `range(to)`, `range(from, to)` or `range(from, to, step)`.
    fn range(&mut self, call: &tree::Expr, args: &[tree::Arg]) -> (Source, Part) {
        let numbers = args.iter().map(|arg| {
            self.expected(&arg.value, &Type::Int, |given| {
                format!("`range` counts with int, and this is {given}")
            })
        });
        let mut numbers: Vec<Expr> = numbers.collect();

        if numbers.is_empty() || numbers.len() > 3 {
            let message = "`range` takes 1 to 3 values".to_owned();
            let write = "range(from, to, step)".to_owned();
            self.wrong_type(call.span, message, "what it takes", write);
            numbers = vec![self.broken_at(call.span)];
        }

        let step = (numbers.len() == 3).then(|| numbers.remove(2));
        if matches!(step, Some(Expr { kind: ExprKind::Int(0), .. })) {
            self.wrong(Kind::Type, call.span, "with steps of 0 this never ends");
        }
        let from = (numbers.len() == 2).then(|| numbers.remove(0));
        let to = numbers.remove(0);
        let (from, step) = (from.map(Box::new), step.map(Box::new));
        (Source::Range { from, to: Box::new(to), step }, Part::new(Type::Int))
    }

    /// `enumerate(xs)`, `enumerate(xs, from)` or `enumerate(xs, start=from)`.
    fn enumerate(&mut self, call: &tree::Expr, args: &[tree::Arg]) -> (Source, Part) {
        let [of, rest @ ..] = args else {
            let message = "`enumerate` takes something to go through".to_owned();
            self.wrong_type(call.span, message, "what it takes", "enumerate(xs)".to_owned());
            return (Source::Zip(vec![]), Part::new(Type::Broken));
        };
        let (of, part) = self.source(&of.value);

        let from = rest.first().map(|from| {
            self.expected(&from.value, &Type::Int, |given| {
                format!("`enumerate` counts with int, and this is {given}")
            })
        });
        if let [_, more, ..] = rest {
            self.wrong(Kind::Type, more.value.span, "`enumerate` takes no more than 2 values");
        }

        let part = Part::Several(vec![Part::new(Type::Int), part]);
        (Source::Enumerate { of: Box::new(of), from }, part)
    }

    /// `reversed(xs)`, for a list or a range.
    fn reversed(&mut self, call: &tree::Expr, args: &[tree::Arg]) -> (Source, Part) {
        let [of] = args else {
            let message = "`reversed` takes one list or range".to_owned();
            self.wrong_type(call.span, message, "what it takes", "reversed(xs)".to_owned());
            return (Source::Zip(vec![]), Part::new(Type::Broken));
        };
        let (source, part) = self.source(&of.value);

        let is_right = match &source {
            Source::List(_) | Source::Range { step: None, .. } => true,
            Source::Zip(parts) => parts.is_empty(),
            _ => false,
        };
        if !is_right {
            let message = "`reversed` goes through a list, or a range with steps of 1".to_owned();
            let write = format!("reversed(list({}))", write_value(&of.value));
            self.wrong_type(of.value.span, message, "make a list of it", write);
        }
        (Source::Reversed(Box::new(source)), part)
    }

    /// `zip(xs, ys)`.
    fn zip(&mut self, args: &[tree::Arg]) -> (Source, Part) {
        let sources = args.iter().map(|arg| self.source(&arg.value));
        let (sources, parts) = sources.unzip();
        (Source::Zip(sources), Part::Several(parts))
    }
}
