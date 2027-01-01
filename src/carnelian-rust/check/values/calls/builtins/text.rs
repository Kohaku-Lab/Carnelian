//! Printing values, reading a line and converting Unicode characters.

use crate::check::checker::Checker;
use crate::check::values::calls::packing::{expanded, unpacks};
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// Checks the arguments of input, print, ord and chr.
    pub(super) fn text_call(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        if function == Function::Print {
            if args.iter().any(unpacks) {
                let flat = expanded(args);
                return self.print_many(&flat, call);
            }
            return self.print_call(args, call);
        }
        let arg = match args {
            [tree::Arg { name: None, value }] => self.value(value),
            [] if function == Function::Input => text("", call),
            _ => {
                let name = function.name();
                let message = format!("`{name}` needs one positional argument");
                self.wrong_type(call.span, message, "call it like this", format!("{name}(x)"));
                return self.not_called(args);
            }
        };

        let arg = if function == Function::Chr { self.position(arg) } else { arg };
        let ty = match function {
            Function::Chr if arg.ty == Type::Int => Type::Str,
            Function::Ord if matches!(arg.ty, Type::Str | Type::Bytes) => Type::Int,
            Function::Input => {
                let prompt = self.as_text(arg);
                self.need_text(&prompt);
                let kind = ExprKind::Builtin { function, args: vec![prompt] };
                let made = Expr { kind, ty: Type::Str, span: call.span };
                return self.handled(made, &["IoError".to_owned()], &write_value(call));
            }
            _ if arg.ty == Type::Broken => return self.broken(),
            _ => {
                let (want, write) = if function == Function::Chr {
                    ("an int", "chr(65)")
                } else {
                    ("one character or byte", "ord(\"A\")")
                };
                let message = format!("`{}` needs {want}, not {}", function.name(), arg.ty);
                self.wrong_type(arg.span, message, "an example", write.to_owned());
                return self.broken();
            }
        };
        (ExprKind::Builtin { function, args: vec![arg] }, ty)
    }

    /// Keeps positional values and the two options in the order the caller wrote them.
    pub(super) fn print_call(&mut self, args: &[tree::Arg], call: &tree::Expr) -> (ExprKind, Type) {
        let mut values = Vec::new();
        let mut options = Vec::new();
        for arg in args {
            let Some(name) = &arg.name else {
                if !options.is_empty() {
                    self.wrong_type(
                        arg.value.span,
                        "a value follows a print option".to_owned(),
                        "give values first",
                        "print(value, end=...)".to_owned(),
                    );
                }

                let value = self.value(&arg.value);
                let value = self.as_text(crate::check::values::stored_numbers(value));
                self.need_text(&value);
                values.push(value);
                continue;
            };

            let key = name.text.as_str();
            if !matches!(key, "sep" | "end") || options.contains(&key) {
                let message = format!("unexpected print option `{key}`");
                self.wrong_type(
                    name.span,
                    message,
                    "the two options",
                    "print(..., sep=\" \", end=\"\\n\")".to_owned(),
                );
                return self.broken();
            }

            options.push(key);
            let value = if matches!(arg.value.kind, tree::ExprKind::None) {
                text(if key == "sep" { " " } else { "\n" }, call)
            } else {
                self.expected(&arg.value, &Type::Str, |ty| format!("`{key}` needs a str, not {ty}"))
            };
            values.push(value);
        }

        finish(values, &options, call)
    }
}

/// Adds the default value for the missing option if only one is specified.
fn finish(mut values: Vec<Expr>, options: &[&str], call: &tree::Expr) -> (ExprKind, Type) {
    let function = match options.first() {
        None => Function::Print,
        Some(first) => {
            let end_first = *first == "end";
            if options.len() == 1 {
                values.push(text(if end_first { " " } else { "\n" }, call));
            }
            Function::PrintWith(end_first)
        }
    };
    (ExprKind::Builtin { function, args: values }, Type::None)
}

/// A default text for a call.
fn text(value: &str, call: &tree::Expr) -> Expr {
    Expr { kind: ExprKind::Text(value.to_owned()), ty: Type::Str, span: call.span }
}
