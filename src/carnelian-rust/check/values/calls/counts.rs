//! How many values a call has to give.

use crate::check::checker::{Checker, Head};
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::builtins::Function;
use crate::types::Type;

/// Whether a value alone does not tell its type: a `lambda`, `None`, and what is empty.
pub fn says_no_type(value: &tree::Expr) -> bool {
    match &value.kind {
        tree::ExprKind::Lambda(_) | tree::ExprKind::None => true,
        tree::ExprKind::List(items) => items.is_empty(),
        tree::ExprKind::Dict(entries) => entries.is_empty(),
        _ => false,
    }
}

/// How a function of the language is written.
pub(super) fn written(function: Function) -> &'static str {
    match function {
        Function::Abs => "abs(x)",
        Function::All => "all(x > 0 for x in xs)",
        Function::Any => "any(x > 0 for x in xs)",
        Function::Base('x') => "hex(integer)",
        Function::Base('o') => "oct(integer)",
        Function::Base(_) => "bin(integer)",
        Function::Bool => "bool(x)",
        Function::Dict => "dict(pairs)",
        Function::Divmod => "divmod(a, b)",
        Function::Pow => "pow(a, b)",

        Function::Bytes => "bytes(xs)",
        Function::Clone => "clone(x)",
        Function::Float => "float(x)",
        Function::Hash => "hash(x)",
        Function::BigInt => "bigint(x)",
        Function::Int => "int(x)",
        Function::Len => "len(xs)",
        Function::List => "list(xs)",

        Function::Max => "max(xs)",
        Function::Min => "min(xs)",
        Function::ReadBytes => "read_bytes(path)",
        Function::ReadText => "read_text(path)",
        Function::Repr => "repr(x)",
        Function::Round => "round(x)",
        Function::Str => "str(x)",
        Function::Sum => "sum(xs)",
        Function::WriteBytes => "write_bytes(path, data)",
        Function::WriteText => "write_text(path, text)",
        _ => "print(x)",
    }
}

/// Optional trailing parameters of ordinary builtins, after the positional arguments.
pub(super) fn optional(function: Function) -> Option<(&'static str, Option<Type>)> {
    match function {
        Function::Round => Some(("ndigits", Some(Type::Int))),
        Function::Int => Some(("base", Some(Type::Int))),
        Function::Sum => Some(("start", None)),
        Function::Pow => Some(("mod", None)),
        _ => None,
    }
}

impl Checker {
    /// Checks the required positional arguments and any optional trailing value.
    pub(super) fn builtin_count(
        &mut self,
        function: Function,
        written: &str,
        count: usize,
        span: Span,
    ) -> bool {
        let required = written.split(", ").count();
        let extra = optional(function);
        if (required..=required + usize::from(extra.is_some())).contains(&count)
            || matches!(function, Function::Min | Function::Max) && count > 0
        {
            return true;
        }

        let (takes, example) = match extra {
            Some((name, _)) => {
                let example = format!("{}, {name})", written.trim_end_matches(')'));
                (format!("{required} or {} values", required + 1), example)
            }
            None => (many(required).to_string(), written.to_owned()),
        };
        let message = format!("`{}` takes {takes}, and gets {}", function.name(), many(count));
        self.wrong_type(span, message, "what it takes", example);
        false
    }

    /// Checks names before arity, with dict literals as the repair for named entries.
    pub fn wrong_keywords(&mut self, function: Function, args: &[tree::Arg], span: Span) -> bool {
        let first = args.iter().find_map(|arg| arg.name.as_ref());
        if function == Function::Dict && (args.is_empty() || first.is_some()) {
            let entries = args.iter().map(|arg| {
                let value = write_value(&arg.value);
                match &arg.name {
                    Some(key) => format!("{:?}: {value}", key.text),
                    None => format!("**dict({value})"),
                }
            });
            let literal = format!("{{{}}}", entries.collect::<Vec<_>>().join(", "));

            let message = match first {
                Some(name) => format!("`dict` takes no `{}`", name.text),
                None => "`dict` needs key-value pairs".to_owned(),
            };
            self.wrong_type(span, message, "write a dict", literal);
            return true;
        }

        let trailing = optional(function).and_then(|(name, _)| {
            let required = written(function).split(", ").count();
            let positional = args.iter().take(required).all(|arg| arg.name.is_none());
            (positional && args.len() == required + 1).then_some(name)
        });

        let options: &[&str] = match function {
            Function::Sorted => &["key", "reverse"],
            Function::Min | Function::Max => &["key", "default"],
            Function::Enumerate => &["start"],
            _ if trailing.is_some() => trailing.as_slice(),
            Function::Print => return false,
            _ => return self.has_keyword(function.name(), args),
        };

        let mut names = args.iter().filter_map(|arg| arg.name.as_ref());
        if let Some(bad) = names.find(|n| !options.contains(&n.text.as_str())) {
            let message = format!("`{}` takes no `{}`", function.name(), bad.text);
            self.unknown(bad.span, message, &bad.text, options.iter().copied());
            return true;
        }
        false
    }

    /// Reports the first keyword in a call that accepts only positional arguments.
    pub fn has_keyword(&mut self, name: &str, args: &[tree::Arg]) -> bool {
        let Some(label) = args.iter().find_map(|arg| arg.name.as_ref()) else { return false };
        let message = format!("`{name}` takes no `{}`", label.text);
        let values = args.iter().map(|arg| write_value(&arg.value)).collect::<Vec<_>>();
        let example = format!("{name}({})", values.join(", "));
        self.wrong_type(label.span, message, "give values in order", example);
        true
    }

    /// Checks that a call gives every value that is needed, and no more.
    pub(super) fn right_count(
        &mut self,
        name: &str,
        head: &Head,
        count: usize,
        given: &[Option<Expr>],
        span: Span,
    ) {
        let missing = missing(head, given);
        let message = if !missing.is_empty() {
            format!("`{name}` also needs {}", missing.join(" and "))
        } else if count > head.params.len() {
            format!("`{name}` takes {}, and gets {}", many(head.params.len()), many(count))
        } else {
            return;
        };

        let takes = format!("{name}({})", head.written.join(", "));
        self.wrong_type(span, message, "what it takes", takes);
    }

    /// The values, with the default where none is given.
    pub(super) fn with_defaults(
        &mut self,
        head: &Head,
        given: Vec<Option<Expr>>,
        span: Span,
    ) -> Vec<Expr> {
        let params = head.params.iter().zip(given);
        let complete: Vec<_> = params
            .map(|(param, value)| {
                if let Some(value) = value {
                    return value;
                }
                let Some(default) = &param.default else { return self.broken_at(span) };
                let mut value = default.value.clone();
                value.span = span;

                let value = self.fit(value, &param.ty);
                self.passed_value(param, value)
            })
            .collect();
        self.check_template_loans(head, &complete);
        complete
    }
}

/// The names of the parameters that have no value and need one.
pub fn missing(head: &Head, given: &[Option<Expr>]) -> Vec<String> {
    let params = head.params.iter().zip(given);
    params
        .filter(|(param, value)| value.is_none() && param.default.is_none())
        .map(|(param, _)| format!("`{}`", param.name))
        .collect()
}

/// How many values, in words.
pub fn many(count: usize) -> String {
    match count {
        0 => "nothing".to_owned(),
        1 => "1 value".to_owned(),
        _ => format!("{count} values"),
    }
}
