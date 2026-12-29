//! What Python may use: only what can go over to it, and does what it says there.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{is_public, Mode, Param};
use crate::source::Span;
use crate::syntax::tree::{Class, Enum, Function, Item, Name};
use crate::types::builtins::ERRORS;
use crate::types::{short, Size, Type};

/// The mark above what Python may use.
pub const PYTHON: &str = "python";

/// What every exception of Python has.
const EXCEPTION: [&str; 3] = ["add_note", "args", "with_traceback"];

impl Checker {
    /// Whether the marks above `name` say that Python may use it. Others are not known.
    pub fn is_python(&mut self, marks: &[Name], name: &Name) -> bool {
        let is_marked = marks.iter().any(|mark| mark.text == PYTHON);

        for mark in marks.iter().filter(|mark| mark.text != PYTHON) {
            let message = format!("there is no `@{}`", mark.text);
            self.unknown(mark.span, message, &mark.text, [PYTHON].into_iter());
        }
        if is_marked && !is_public(&name.text) {
            let message = format!("`{}` stays in its file, and `@python` shows it", name.text);
            let write = name.text.trim_start_matches('_').to_owned();
            self.wrong(Kind::Name, name.span, format!("{message}; a public name is `{write}`"));
        }
        is_marked
    }

    /// Checks what a declaration shows to Python.
    pub fn for_python(&mut self, item: &Item, head: Option<&Head>) {
        match (item, head) {
            (Item::Function(function), Some(head)) => {
                if self.is_python(&function.marks, &function.name) {
                    self.function_for_python(function, head);
                }
            }

            (Item::Class(class), Some(head)) => {
                if self.pythons.contains(&class.name.text) {
                    self.class_for_python(class, head);
                }
            }
            (Item::Enum(one), _) if self.pythons.contains(&one.name.text) => {
                self.enum_for_python(one);
            }
            _ => {}
        }
    }

    /// Checks what the variants of an enum hold, and its public methods.
    fn enum_for_python(&mut self, one: &Enum) {
        let heads = self.variants.get(&one.name.text).cloned().unwrap_or_default();
        for (variant, (_, head)) in one.variants.iter().zip(&heads) {
            for (written, part) in variant.parts.iter().zip(&head.params) {
                self.goes_to_python(&part.ty, written.ty.name.span);
            }
        }

        for method in one.methods.iter().filter(|method| is_public(&method.name.text)) {
            let key = (one.name.text.clone(), method.name.text.clone());
            let Some(head) = self.methods.get(&key).cloned() else {
                continue;
            };
            if head.receiver == Some(Mode::Mutable) {
                let message = format!("a `{}` of Python never changes", one.name.text);
                let write = format!("-> {}:", one.name.text);
                self.wrong_type(method.name.span, message, "give the new one back", write);
            }
            self.function_for_python(method, &head);
        }
    }

    /// Checks the fields and the public methods of a class.
    fn class_for_python(&mut self, class: &Class, head: &Head) {
        for (field, param) in class.fields.iter().zip(&head.params) {
            self.goes_to_python(&param.ty, field.ty.name.span);

            if head.is_error && EXCEPTION.contains(&param.name.as_str()) {
                let message =
                    format!("every exception of Python has a `{}` of its own", param.name);
                self.wrong(Kind::Name, field.name.span, message);
            }
        }

        for method in class.methods.iter().filter(|method| is_public(&method.name.text)) {
            if head.is_error {
                let message = "Python cannot call the methods of an error";
                self.wrong(Kind::Type, method.name.span, message);
            }

            let key = (class.name.text.clone(), method.name.text.clone());
            if let Some(head) = self.methods.get(&key).cloned() {
                self.function_for_python(method, &head);
            }
        }
    }

    /// Checks what a function takes, gives and raises.
    fn function_for_python(&mut self, function: &Function, head: &Head) {
        for (written, param) in function.params.iter().zip(&head.params) {
            self.goes_to_python(&param.ty, written.ty.name.span);
            self.change_is_seen(param, written.name.span);
        }

        if let Some(gives) = &function.gives {
            self.goes_to_python(&head.gives, gives.name.span);
        }

        for error in &function.raises {
            let is_known = ERRORS.contains(&error.text.as_str());
            if !is_known && self.errors.contains(&self.full(&error.text)) {
                self.is_marked(&self.full(&error.text), error.span);
            }
            if self.is_taken_error(&error.text) {
                let message = format!("Python has nothing for the error `{}`", error.text);
                let write = "or raise SomeError(...)".to_owned();
                self.wrong_type(error.span, message, "raise one of your own", write);
            }
        }
    }

    /// Checks that Python sees everything that changes in a `mutable` parameter. The objects in a list
    /// of Python stay what they are, and those in Rust are others.
    fn change_is_seen(&mut self, param: &Param, span: Span) {
        let can_change_inside = match &param.ty {
            Type::List(item) => item.can_change(),
            Type::Dict(_, value) => value.can_change(),
            Type::Tuple(_) | Type::Enum(_) => true,
            _ => false,
        };

        if param.mode == Mode::Mutable && can_change_inside {
            let message = format!("Python would not see what changes inside of `{}`", param.name);
            let write = format!("-> {}:", param.ty);
            self.wrong_type(span, message, "give the new one back", write);
        }
    }

    /// Checks that Python may use every class in a type.
    fn goes_to_python(&mut self, ty: &Type, span: Span) {
        match ty {
            Type::List(item) if **item == Type::Sized(Size::U8) => {
                let message = "Python has the same for this as for bytes".to_owned();
                self.wrong_type(span, message, "take or give these", "bytes".to_owned());
            }

            Type::List(item) | Type::Maybe(item) => self.goes_to_python(item, span),
            Type::Set(item) => self.goes_to_python(item, span),
            Type::Tuple(parts) => parts.iter().for_each(|part| self.goes_to_python(part, span)),
            Type::Dict(key, value) => {
                self.goes_to_python(key, span);
                self.goes_to_python(value, span);
            }
            Type::Enum(one) => self.is_marked(&one.name, span),

            Type::Class(name) if self.errors.contains(name) => {
                let message =
                    format!("`{}` is an error, and Python can only catch it", short(name));
                self.wrong(Kind::Type, span, message);
            }
            Type::Class(name) => self.is_marked(name, span),
            Type::Rust(one) => {
                let message = format!("Python has nothing for a `{}`", one.name());
                self.wrong(Kind::Type, span, message);
            }
            _ => {}
        }
    }

    /// Checks that a class has the mark.
    fn is_marked(&mut self, name: &str, span: Span) {
        if !self.pythons.contains(name) {
            let message = format!("Python meets `{}` here, and may not use it", short(name));
            let kind = if self.enums.contains_key(name) { "enum" } else { "class" };
            let how = format!("say so above the {kind}");
            self.wrong_type(span, message, &how, format!("@{PYTHON}"));
        }
    }
}
