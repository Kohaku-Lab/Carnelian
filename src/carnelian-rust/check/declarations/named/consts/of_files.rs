//! Values that have a name in the whole file.

use crate::check::checker::Checker;
use crate::check::declarations::named::consts::fixed::{not_fixed, of_floats, of_ints};
use crate::check::values::kept_in;
use crate::diagnostics::Kind;
use crate::program::{Const, Expr, ExprKind};
use crate::syntax::tree;
use crate::types::{Size, Type};

impl Checker {
    /// Gives each name of a group its own constant, all made from earlier declarations only.
    pub fn separate_constants(&mut self, items: &[tree::Item]) -> Vec<tree::Item> {
        let mut separate = Vec::new();
        for item in items {
            let group = match item {
                tree::Item::Const(group) if !group.others.is_empty() => group,
                _ => {
                    separate.push(item.clone());
                    continue;
                }
            };

            let names = || std::iter::once(&group.name).chain(&group.others);
            let parts = match &group.value.kind {
                tree::ExprKind::Tuple(parts) | tree::ExprKind::List(parts)
                    if parts.len() == names().count() =>
                {
                    parts
                }

                _ => {
                    let message =
                        format!("these {} names need as many values written out", names().count());
                    let example = names().map(|_| "0").collect::<Vec<_>>().join(", ");
                    self.wrong_type(group.value.span, message, "write the values", example);
                    continue;
                }
            };

            let before = |name: &str| !names().any(|one| one.text == name);
            for (name, value) in names().zip(parts) {
                let sibling = not_fixed(value, &before, &|_| true);
                if let Some(span) =
                    sibling.filter(|_| not_fixed(value, &|_| true, &|_| true).is_none())
                {
                    let message = "these names get their values together".to_owned();
                    let what = "use a value from an earlier line";
                    self.wrong_type(span, message, what, "0".to_owned());
                }

                let one = tree::Const {
                    name: name.clone(),
                    others: Vec::new(),
                    ty: None,
                    value: value.clone(),
                };
                separate.push(tree::Item::Const(one));
            }
        }
        separate
    }

    /// `name: ty = value` at the left edge of a file.
    pub fn constant(&mut self, one: &tree::Const) {
        let (name, said) = (&one.name, one.ty.as_ref().map(|ty| self.type_of(ty)));

        let fixed = not_fixed(&one.value, &|name| self.is_const(name), &|name| {
            self.is_made_of_fields(name)
        });

        let value = if let Some(span) = fixed {
            self.not_constant(one, span);
            Expr { ty: said.unwrap_or(Type::Broken), ..self.broken_at(name.span) }
        } else {
            let value = match &said {
                Some(ty) => self.expected(&one.value, ty, |given| {
                    format!("`{}` is {ty}, and this is {given}", name.text)
                }),
                None => self.value(&one.value),
            };

            if value.ty == Type::None {
                let message = format!("nothing says what `{}` is when it is not None", name.text);
                let write = format!("{}: int | None = None", name.text);
                self.wrong_type(value.span, message, "say its type", write);
            }
            self.folded(value)
        };

        let made = Const { name: name.text.clone(), value, span: name.span };
        // A use means the first.
        self.consts.entry(name.text.clone()).or_insert(made);
    }

    /// Points to the constructor or expression that would have to run.
    fn not_constant(&mut self, one: &tree::Const, span: crate::source::Span) {
        let mut custom = None;
        one.value.walk(&mut |node| {
            if let tree::ExprKind::Name(name) = &node.kind {
                let head = self.heads.get(&self.full(name));
                if node.span == span && head.is_some_and(|head| head.makes.is_some()) {
                    custom = Some(name.clone());
                }
            }
        });

        if let Some(class) = custom {
            let message = "a constant cannot run `__init__`".to_owned();
            let write = format!("def make_{}() -> {class}:", one.name.text.to_lowercase());
            self.wrong_type(span, message, "make it in a function", write);
        } else {
            let message = "a value of the whole file is written out, or made of others above it";
            self.wrong(Kind::Type, span, message);
        }
    }

    /// Whether a name means a class whose objects are made of their fields alone, without lines that run.
    pub fn is_made_of_fields(&self, name: &str) -> bool {
        let head = self.heads.get(&self.full(name));
        head.is_some_and(|head| head.is_class && !head.is_error && head.makes.is_none())
    }

    /// Whether a name means a value of the whole file.
    pub fn is_const(&self, name: &str) -> bool {
        self.consts.contains_key(&self.full(name))
    }

    /// Checks that a name that gets a value in a function does not have one in the whole file. Python
    /// would not find that one anywhere in the function.
    pub fn is_not_const(&mut self, name: &tree::Name) {
        if !self.is_said(name.span)
            && self.is_const(&name.text)
            && !self.names.contains_key(&name.text)
        {
            let message =
                format!("`{}` is a value of the whole file, and never changes", name.text);
            self.wrong_type(name.span, message, "use another name", "own = ...".to_owned());
        }
    }

    /// The same value, where numbers and texts are worked out now.
    pub(super) fn folded(&mut self, mut value: Expr) -> Expr {
        match &mut value.kind {
            ExprKind::List(all) | ExprKind::Set(all) | ExprKind::Tuple(all) => {
                *all = std::mem::take(all).into_iter().map(|one| self.folded(one)).collect();
            }
            ExprKind::Variant { args, .. } | ExprKind::Make { args, .. } => {
                *args = std::mem::take(args).into_iter().map(|one| self.folded(one)).collect();
            }

            ExprKind::Dict(all) => {
                let entries = std::mem::take(all).into_iter();
                *all = entries.map(|(key, one)| (self.folded(key), self.folded(one))).collect();
            }
            ExprKind::Some(inner) => {
                let made = self.folded((**inner).clone());
                **inner = made;
            }

            ExprKind::Narrowed(inner) => {
                if let Type::Sized(size) = value.ty {
                    **inner = self.folded_in(size, (**inner).clone());
                }
            }

            _ if value.ty == Type::BigInt => {}
            ExprKind::Const(_) | ExprKind::ClassConst { .. } | ExprKind::Broken => {}
            _ => match self.worked_out(&value) {
                Some(kind) => value.kind = kind,
                None if self.is_refused(&value) => {}
                None => {
                    let message = "this does not fit, or is only known when the program runs";
                    self.wrong(Kind::Type, value.span, message);
                }
            },
        }
        value
    }

    /// Whether something in a value was refused already.
    fn is_refused(&self, value: &Expr) -> bool {
        let is_so = match &value.kind {
            ExprKind::Broken => true,
            ExprKind::Const(name) => {
                self.consts.get(name).is_some_and(|one| self.is_refused(&one.value))
            }
            ExprKind::ClassConst { of, name } => self
                .class_consts
                .get(&(of.clone(), name.clone()))
                .is_some_and(|one| self.is_refused(&one.value)),
            _ => false,
        };
        is_so || value.children().into_iter().any(|one| self.is_refused(one))
    }

    /// The number that a value of this size keeps.
    fn folded_in(&mut self, size: Size, value: Expr) -> Expr {
        let Some(number) = self.worked_out(&value) else {
            // This says what is wrong.
            return self.folded(value);
        };
        if let Some(kind) = kept_in(&number, size) {
            let ty = if size.is_float() { Type::Float } else { Type::Int };
            return Expr { kind, ty, ..value };
        }

        self.has_room(&Expr { kind: number, ..value.clone() }, size);
        self.broken_at(value.span)
    }

    /// The number, the text or the bool that a value is, if that can be known now.
    fn worked_out(&self, value: &Expr) -> Option<ExprKind> {
        Some(match &value.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => value.kind.clone(),
            ExprKind::Text(_) | ExprKind::Bytes(_) | ExprKind::Nothing => value.kind.clone(),
            ExprKind::Const(name) => self.worked_out(&self.consts.get(name)?.value)?,
            ExprKind::ClassConst { of, name } => {
                self.worked_out(&self.class_consts.get(&(of.clone(), name.clone()))?.value)?
            }

            ExprKind::ToFloat(inner) => ExprKind::Float(self.as_float(inner)?),
            ExprKind::Widened(inner) => self.worked_out(inner)?,
            ExprKind::Narrowed(inner) => match value.ty {
                Type::Sized(size) => kept_in(&self.worked_out(inner)?, size)?,
                _ => return None,
            },

            ExprKind::Negate(inner) => match self.worked_out(inner)? {
                ExprKind::Int(number) => ExprKind::Int(number.checked_neg()?),
                ExprKind::Float(number) => ExprKind::Float(-number),
                _ => return None,
            },
            ExprKind::Not(inner) => match self.worked_out(inner)? {
                ExprKind::Bool(one) => ExprKind::Bool(!one),
                _ => return None,
            },

            ExprKind::Join { left, right } => {
                match (self.worked_out(left)?, self.worked_out(right)?) {
                    (ExprKind::Text(left), ExprKind::Text(right)) => ExprKind::Text(left + &right),
                    _ => return None,
                }
            }

            ExprKind::Arithmetic { op, left, right } if value.ty == Type::Int => {
                match (self.worked_out(left)?, self.worked_out(right)?) {
                    (ExprKind::Int(left), ExprKind::Int(right)) => {
                        ExprKind::Int(of_ints(*op, left, right)?)
                    }
                    _ => return None,
                }
            }

            ExprKind::Arithmetic { op, left, right } if value.ty == Type::Float => {
                let made = of_floats(*op, self.as_float(left)?, self.as_float(right)?)?;
                ExprKind::Float(Some(made).filter(|made| made.is_finite())?)
            }
            _ => return None,
        })
    }

    /// A number as a float, if it can be known now.
    fn as_float(&self, value: &Expr) -> Option<f64> {
        match self.worked_out(value)? {
            // Only an int up to here is the same as a float.
            ExprKind::Int(number) if number.unsigned_abs() <= 1 << 53 => Some(number as f64),
            ExprKind::Float(number) => Some(number),
            _ => None,
        }
    }
}
