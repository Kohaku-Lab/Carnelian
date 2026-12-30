//! Formatting already evaluated values, in the order of their holes or print arguments.

use crate::form::rust::{Expr, Helper, Sign};
use crate::form::words::shown::or_none;
use crate::form::words::Words;
use crate::program::{Op, Spec};
use crate::types::builtins::Function;
use crate::types::Type;

impl Words<'_> {
    /// A print operation. The last two arguments of `PrintWith` are in their written order.
    pub fn print(&mut self, function: Function, mut args: Vec<(&Type, Expr)>) -> Expr {
        if let Function::PrintWith(end_first) = function {
            let Some((_, last)) = args.pop() else { return missing() };
            let Some((_, first)) = args.pop() else { return missing() };
            let values = args.into_iter().map(|(ty, x)| self.display(ty, x).borrow()).collect();
            let args = vec![Expr::Array(values).borrow(), first, last, Expr::Bool(end_first)];
            return self.help(Helper::PrintWith, args);
        }

        let template = vec!["{}"; args.len()].join(" ");
        let args = args.into_iter().map(|(ty, x)| self.display(ty, x)).collect();
        Expr::Format { prints: true, template, args }
    }

    /// Each value uses one slot. Braces in literal parts never consume a slot.
    pub fn format(&mut self, parts: &[Result<String, Spec>], values: Vec<(&Type, Expr)>) -> Expr {
        let mut values = values.into_iter();
        let mut template = String::new();
        let mut args = Vec::new();

        for part in parts {
            match part {
                Ok(text) => template.push_str(&text.replace('{', "{{").replace('}', "}}")),
                Err(spec) => {
                    let Some((ty, value)) = values.next() else { return missing() };
                    let (arg, width) = self.formatted(ty, value, spec);
                    args.push(arg);
                    template.push_str(&format!("{{{width}}}"));
                }
            }
        }

        if values.next().is_some() {
            return missing();
        }
        Expr::Format { prints: false, template, args }
    }

    /// Direct display needs no intermediate allocation for scalars or text.
    fn display(&mut self, ty: &Type, value: Expr) -> Expr {
        match ty {
            Type::Str | Type::Int | Type::BigInt | Type::Distinct(..) => value,
            Type::Bool => self.help(Helper::BoolText, vec![value]),
            Type::Maybe(inner) if **inner == Type::Str => or_none(value),
            _ => self.shown(ty, value),
        }
    }

    /// The text before width, and the Rust width and alignment for it.
    fn formatted(&mut self, ty: &Type, value: Expr, spec: &Spec) -> (Expr, String) {
        let mut part = match spec.digits {
            Some(digits) => self.fixed(ty, value, digits, spec.is_percent),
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

        if spec.width == 0 {
            return (part, String::new());
        }

        if spec.has_zeros {
            let value = self.help(Helper::Zeros, vec![part.borrow(), Expr::Int(spec.width as i64)]);
            return (value, String::new());
        }
        let right = ty.is_number() && !spec.repr;
        let align = spec.align.unwrap_or(if right { '>' } else { '<' });
        let fill = spec.fill.map_or_else(String::new, String::from);
        (part, format!(":{fill}{align}{}", spec.width))
    }

    /// A number with a fixed number of decimal places, optionally in hundredths.
    fn fixed(&mut self, ty: &Type, value: Expr, digits: usize, percent: bool) -> Expr {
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
        self.help(Helper::Fixed, vec![number, Expr::Int(digits as i64)])
    }
}

/// A missing argument is not a request to drop a hole.
fn missing() -> Expr {
    Expr::name("todo!(\"no Rust yet for mismatched format arguments\")")
}
