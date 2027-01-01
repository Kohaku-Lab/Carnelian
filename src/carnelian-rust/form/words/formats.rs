//! Formatting already evaluated values, in the order of their holes or print arguments.

use crate::form::rust::{Expr, Helper, Sign};
use crate::form::words::shown::or_none;
use crate::form::words::Words;
use crate::program::{Op, Spec};
use crate::types::builtins::Function;
use crate::types::{Size, Type};

/// A formatted hole that already owns its String.
fn already_text(value: &Expr) -> bool {
    match value {
        Expr::Format { prints: false, .. } => true,
        Expr::Method { name, .. } => name == "to_string",

        Expr::Help { helper, .. } => {
            matches!(
                helper,
                Helper::Repr
                    | Helper::FloatText
                    | Helper::Zeros
                    | Helper::Grouped
                    | Helper::Radix
                    | Helper::Scientific
                    | Helper::Numeral
            )
        }

        _ => false,
    }
}

impl Words<'_> {
    /// A print operation. The last two arguments of `PrintWith` are in their written order.
    pub fn print(&mut self, function: Function, mut args: Vec<(&Type, Expr)>) -> Option<Expr> {
        if let Function::PrintWith(end_first) = function {
            let (_, last) = args.pop()?;
            let (_, first) = args.pop()?;
            let values = args.into_iter().map(|(ty, x)| self.display(ty, x).borrow()).collect();
            let args = vec![Expr::Array(values).borrow(), first, last, Expr::Bool(end_first)];
            return Some(self.help(Helper::PrintWith, args));
        }

        let template = vec!["{}"; args.len()].join(" ");
        let args = args.into_iter().map(|(ty, x)| self.display(ty, x)).collect();
        Some(Expr::Format { prints: true, template, args })
    }

    /// A hole uses one slot plus the sizes it computes.
    pub fn format(
        &mut self,
        parts: &[Result<String, Spec>],
        values: Vec<(&Type, Expr)>,
    ) -> Option<Expr> {
        let mut values = values.into_iter();
        let mut template = String::new();
        let mut args = Vec::new();
        let mut widths = Vec::new();
        let count = parts.iter().filter(|part| part.is_err()).count();

        for part in parts {
            match part {
                Ok(text) => template.push_str(&text.replace('{', "{{").replace('}', "}}")),
                Err(spec) => {
                    let (ty, value) = values.next()?;
                    let mut size = |takes: bool| {
                        takes.then(|| values.next().map(|(_, v)| v.cast("usize"))).flatten()
                    };
                    let width = size(spec.takes_width);
                    let digits = size(spec.takes_digits);

                    let (arg, mut field) = self.formatted(ty, value, spec, digits, &width);
                    if let Some(width) = width.filter(|_| !spec.has_zeros) {
                        field += &format!("{}$", count + widths.len());
                        widths.push(width);
                    }
                    args.push(arg);
                    template.push_str(&format!("{{{field}}}"));
                }
            }
        }

        args.extend(widths);
        if values.next().is_some() {
            return None;
        }

        if template == "{}" && args.len() == 1 {
            let value = args.remove(0);
            return Some(match crate::form::nicer::Nicer::chosen().texts {
                true if already_text(&value) => value,
                true => value.said(),
                false => value.method("to_string", vec![]),
            });
        }
        Some(Expr::Format { prints: false, template, args })
    }

    /// Direct display needs no intermediate allocation for scalars or text.
    fn display(&mut self, ty: &Type, value: Expr) -> Expr {
        match ty {
            Type::Str | Type::Int | Type::BigInt | Type::Distinct(..) => value,
            Type::Bool => self.help(Helper::BoolText, vec![value]),
            Type::Sized(size) if !size.is_float() && crate::form::nicer::Nicer::chosen().texts => {
                value
            }
            Type::Maybe(inner) if **inner == Type::Str => or_none(value),
            _ => self.shown(ty, value),
        }
    }

    /// The text before width, and the Rust width and alignment for it.
    fn formatted(
        &mut self,
        ty: &Type,
        value: Expr,
        spec: &Spec,
        digits: Option<Expr>,
        width: &Option<Expr>,
    ) -> (Expr, String) {
        let mut part = match spec.digits {
            Some(n) => {
                let count = digits.unwrap_or(Expr::Int(n as i64));
                self.decimal(ty, value, count, spec)
            }
            None if spec.radix.is_some() => self.radix(ty, value, spec.radix),
            None if spec.repr => self.repr(ty, value),
            None => self.display(ty, value),
        };

        let number = spec.digits.is_some() || matches!(ty.widened(), Type::Int | Type::BigInt);
        let marked = spec.sign.is_some() || spec.alternate || spec.radix.is_some();
        let needs_text = marked || spec.is_grouped || spec.has_zeros && !spec.is_percent;
        if number && spec.radix.is_none() && spec.exponent.is_none() && needs_text {
            part = part.method("to_string", vec![]);
        }
        if spec.is_grouped {
            part = self.help(Helper::Grouped, vec![part.borrow()]);
        }
        if spec.is_percent {
            part = Expr::Format { prints: false, template: "{}%".into(), args: vec![part] };
        }

        if marked {
            part = self.marked(part, spec, width);
            if spec.has_zeros {
                return (part, String::new());
            }
        }
        if spec.width == 0 && width.is_none() {
            return (part, String::new());
        }

        if spec.has_zeros {
            let count = width.clone().unwrap_or(Expr::Int(spec.width as i64));
            let value = self.help(Helper::Zeros, vec![part.borrow(), count]);
            return (value, String::new());
        }

        let right = ty.widened().is_number() && !spec.repr;
        let align = spec.align.unwrap_or(if right { '>' } else { '<' });
        let fill = spec.fill.map_or_else(String::new, String::from);
        let literal = if width.is_none() { spec.width.to_string() } else { String::new() };
        (part, format!(":{fill}{align}{literal}"))
    }

    /// The digits of a signed magnitude in the requested base.
    fn radix(&mut self, ty: &Type, value: Expr, code: Option<char>) -> Expr {
        let base = match code {
            Some('b') => 2,
            Some('o') => 8,
            _ => 16,
        };

        let digits = match ty {
            Type::BigInt => value.method("to_str_radix", vec![Expr::Int(base)]),
            Type::Sized(Size::U64 | Size::Usize) => {
                let field = match base {
                    2 => "{:b}",
                    8 => "{:o}",
                    _ => "{:x}",
                };
                Expr::Format { prints: false, template: field.into(), args: vec![value] }
            }

            Type::Sized(_) => self.help(Helper::Radix, vec![value.cast("i64"), Expr::Int(base)]),
            _ => self.help(Helper::Radix, vec![value, Expr::Int(base)]),
        };

        match code {
            Some('X') => digits.method("to_ascii_uppercase", vec![]),
            _ => digits,
        }
    }

    /// The sign and base prefix stand to the left of any leading zeros.
    fn marked(&mut self, part: Expr, spec: &Spec, width: &Option<Expr>) -> Expr {
        let sign = match spec.sign {
            Some(c @ ('+' | ' ')) => c.to_string(),
            _ => String::new(),
        };
        let prefix = match spec.radix {
            Some(base) if spec.alternate => format!("0{base}"),
            _ => String::new(),
        };
        if sign.is_empty() && prefix.is_empty() && !spec.has_zeros {
            return part;
        }

        let count = if spec.has_zeros {
            width.clone().unwrap_or(Expr::Int(spec.width as i64))
        } else {
            Expr::Int(0)
        };
        self.help(Helper::Numeral, vec![part.borrow(), Expr::Text(sign), Expr::Text(prefix), count])
    }

    /// A number with a fixed precision, in ordinary or exponential notation.
    fn decimal(&mut self, ty: &Type, value: Expr, digits: Expr, spec: &Spec) -> Expr {
        let mut number = match ty {
            Type::BigInt => {
                let float = Expr::call("carnelian_std::bigint::float", value);
                self.help(Helper::BigResult, vec![float, self.line.clone()])
            }
            Type::Float | Type::Sized(Size::F64) => value,
            _ => value.cast("f64"),
        };

        if let Some(code) = spec.exponent {
            let kind = Expr::Text(code.to_string());
            let args = vec![number, digits, kind, Expr::Bool(spec.alternate)];
            return self.help(Helper::Scientific, args);
        }
        if spec.is_percent {
            number = Expr::binary(number, Sign::Op(Op::Multiply), Expr::Float(100.0));
        }
        self.help(Helper::Fixed, vec![number, digits])
    }
}
