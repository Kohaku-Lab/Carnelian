//! Formatting already evaluated values, in the order of their holes or print arguments.

use crate::form::rust::{Expr, Helper, Sign};
use crate::form::words::shown::or_none;
use crate::form::words::Words;
use crate::program::{Op, Spec};
use crate::types::builtins::Function;
use crate::types::Type;

/// A formatted hole that already owns its String.
fn already_text(value: &Expr) -> bool {
    match value {
        Expr::Format { prints: false, .. } => true,
        Expr::Method { name, .. } => name == "to_string",
        Expr::Help { helper, .. } => {
            matches!(helper, Helper::Repr | Helper::FloatText | Helper::Zeros | Helper::Grouped)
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
            Type::Sized(size)
                if *size != crate::types::Size::F32
                    && crate::form::nicer::Nicer::chosen().texts =>
            {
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
                self.fixed(ty, value, count, spec.is_percent)
            }
            None if spec.repr => self.repr(ty, value),
            None => self.display(ty, value),
        };

        let number = spec.digits.is_some() || matches!(ty, Type::Int | Type::BigInt);
        if number && (spec.is_grouped || spec.has_zeros && !spec.is_percent) {
            part = part.method("to_string", vec![]);
        }
        if spec.is_grouped {
            part = self.help(Helper::Grouped, vec![part.borrow()]);
        }
        if spec.is_percent {
            part = Expr::Format { prints: false, template: "{}%".into(), args: vec![part] };
        }

        if spec.width == 0 && width.is_none() {
            return (part, String::new());
        }

        if spec.has_zeros {
            let count = width.clone().unwrap_or(Expr::Int(spec.width as i64));
            let value = self.help(Helper::Zeros, vec![part.borrow(), count]);
            return (value, String::new());
        }

        let right = ty.is_number() && !spec.repr;
        let align = spec.align.unwrap_or(if right { '>' } else { '<' });
        let fill = spec.fill.map_or_else(String::new, String::from);
        let literal = if width.is_none() { spec.width.to_string() } else { String::new() };
        (part, format!(":{fill}{align}{literal}"))
    }

    /// A number with a fixed number of decimal places, optionally in hundredths.
    fn fixed(&mut self, ty: &Type, value: Expr, digits: Expr, percent: bool) -> Expr {
        let mut number = match ty {
            Type::BigInt => {
                let float = Expr::call("carnelian_std::bigint::float", value);
                self.help(Helper::BigResult, vec![float, self.line.clone()])
            }
            Type::Float => value,
            _ => value.cast("f64"),
        };

        if percent {
            number = Expr::binary(number, Sign::Op(Op::Multiply), Expr::Float(100.0));
        }
        self.help(Helper::Fixed, vec![number, digits])
    }
}
