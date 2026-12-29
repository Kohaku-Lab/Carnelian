//! Values that have a name in the whole file.

use crate::check::checker::Checker;
use crate::check::declarations::named::fixed::{not_fixed, of_floats, of_ints};
use crate::diagnostics::Kind;
use crate::program::{Const, Expr, ExprKind};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `name: ty = value` at the left edge of a file.
    pub fn constant(&mut self, one: &tree::Const) {
        let (name, said) = (&one.name, one.ty.as_ref().map(|ty| self.type_of(ty)));

        let value = if let Some(span) = not_fixed(&one.value, &|name| self.is_const(name)) {
            let message = "a value of the whole file is written out, or made of others above it";
            self.wrong(Kind::Type, span, message);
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
        self.consts.insert(name.text.clone(), made);
    }

    /// Whether a name means a value of the whole file.
    pub fn is_const(&self, name: &str) -> bool {
        self.consts.contains_key(&self.full(name))
    }

    /// Checks that a name that gets a value in a function does not have one in the whole file. Python
    /// would not find that one anywhere in the function.
    pub fn is_not_const(&mut self, name: &tree::Name) {
        let is_said = self.found.iter().any(|one| one.span == name.span);
        if !is_said && self.is_const(&name.text) && !self.names.contains_key(&name.text) {
            let message =
                format!("`{}` is a value of the whole file, and never changes", name.text);
            self.wrong_type(name.span, message, "use another name", "own = ...".to_owned());
        }
    }

    /// The same value, where numbers and texts are worked out now.
    fn folded(&mut self, mut value: Expr) -> Expr {
        match &mut value.kind {
            ExprKind::List(all) | ExprKind::Set(all) | ExprKind::Tuple(all) => {
                *all = std::mem::take(all).into_iter().map(|one| self.folded(one)).collect();
            }
            ExprKind::Variant { args, .. } => {
                *args = std::mem::take(args).into_iter().map(|one| self.folded(one)).collect();
            }

            ExprKind::Dict(all) => {
                let entries = std::mem::take(all).into_iter();
                *all = entries.map(|(key, one)| (self.folded(key), self.folded(one))).collect();
            }
            ExprKind::Some(inner) | ExprKind::Narrowed(inner) => {
                let made = self.folded((**inner).clone());
                **inner = made;
            }

            ExprKind::Const(_) | ExprKind::Broken => {}
            _ => match self.worked_out(&value) {
                Some(kind) => value.kind = kind,
                None => {
                    let message = "this does not fit, or is only known when the program runs";
                    self.wrong(Kind::Type, value.span, message);
                }
            },
        }
        value
    }

    /// The number, the text or the bool that a value is, if that can be known now.
    fn worked_out(&self, value: &Expr) -> Option<ExprKind> {
        Some(match &value.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => value.kind.clone(),
            ExprKind::Text(_) | ExprKind::Bytes(_) | ExprKind::Nothing => value.kind.clone(),
            ExprKind::Const(name) => self.worked_out(&self.consts.get(name)?.value)?,

            ExprKind::ToFloat(inner) => ExprKind::Float(self.as_float(inner)?),
            ExprKind::Widened(inner) | ExprKind::Narrowed(inner) => self.worked_out(inner)?,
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
