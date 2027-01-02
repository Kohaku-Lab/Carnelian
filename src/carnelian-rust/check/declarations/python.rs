//! What Python may use: only what can go over to it, and does what it says there.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{is_public, Mode, Param};
use crate::source::Span;
use crate::stdlib::{python_exception, ROOT};
use crate::syntax::tree::{Class, Const, Enum, Function, Item, Name, Trait};
use crate::types::{builtins::family, is_of_project, short, Size, Type};

/// What every exception of Python has.
const EXCEPTION: [&str; 3] = ["add_note", "args", "with_traceback"];

impl Checker {
    /// Checks what a declaration shows to Python.
    pub fn for_python(&mut self, item: &Item, head: Option<&Head>) {
        match (item, head) {
            (Item::Function(function), Some(head)) => {
                if self.is_shown_to_python(function.exported.as_ref(), &function.name) {
                    self.is_in_test = false;
                    self.is_there_for(&function.name.text, head, function.name.span);
                    self.function_for_python(function, head);
                }
            }

            (Item::Class(class), Some(head)) if self.pythons.contains(&class.name.text) => {
                self.class_for_python(class, head);
                self.has_near_traits(&class.name);
            }

            (Item::Enum(one), _) if self.pythons.contains(&one.name.text) => {
                self.enum_for_python(one);
                self.has_near_traits(&one.name);
            }
            (Item::Trait(one), _) => self.trait_for_python(one),
            _ => {}
        }
    }

    /// Checks what the variants of an enum hold, and its public methods.
    fn enum_for_python(&mut self, one: &Enum) {
        let heads = self.variants.get(&one.name.text).cloned().unwrap_or_default();
        for (variant, (_, head)) in one.variants.iter().zip(&heads) {
            for (written, part) in variant.parts.iter().zip(&head.params) {
                self.goes_to_python(&part.ty, written.ty.name.span);
                self.variant_for_python(part, written.ty.name.span);
                self.python_param_name(&written.name);
            }
        }

        self.consts_for_python(&one.name.text, &one.consts);
        for method in one.methods.iter().filter(|method| is_public(&method.name.text)) {
            let key = (one.name.text.clone(), method.name.text.clone());
            let Some(head) = self.methods.get(&key).cloned() else { continue };
            if head.receiver == Some(Mode::Mutable) {
                let message = format!("a `{}` of Python never changes", one.name.text);
                let write = format!("-> {}:", one.name.text);
                self.wrong_type(method.name.span, message, "give the new one back", write);
            }
            self.function_for_python(method, &head);
        }
    }

    /// Checks the public constants of a class or an enum.
    fn consts_for_python(&mut self, of: &str, written: &[Const]) {
        for one in self.consts_of(of, written).iter().filter(|one| is_public(&one.name)) {
            self.goes_to_python(&one.value.ty, one.span);
        }
    }

    /// Checks the fields and the public methods of a class.
    fn class_for_python(&mut self, class: &Class, head: &Head) {
        if !class.generics.is_empty() {
            let message = "Python does not get a class that leaves a type open so far";
            self.wrong(Kind::Type, class.name.span, message);
        }
        if let (Some(maker), Some(makes)) = (&class.maker, &head.makes) {
            self.function_for_python(maker, makes);
        }

        for (field, param) in class.fields.iter().zip(&head.params) {
            let is_given = head.makes.is_none() && (head.is_error || !param.is_hidden());
            if is_public(&param.name) || is_given {
                self.goes_to_python(&param.ty, field.ty.name.span);
                self.field_for_python(param, head.is_error, field.ty.name.span);
            }
            if is_given && !head.is_error {
                self.python_param_name(&field.name);
            }

            if head.is_error && EXCEPTION.contains(&param.name.as_str()) {
                let message =
                    format!("every exception of Python has a `{}` of its own", param.name);
                self.wrong(Kind::Name, field.name.span, message);
            }
        }

        if !head.is_error {
            self.consts_for_python(&class.name.text, &class.consts);
        }

        let is_shown = |name: &str| is_public(name) || name.starts_with("__");
        for method in class.methods.iter().filter(|method| is_shown(&method.name.text)) {
            if head.is_error && method.name.text != "__str__" {
                let message = "Python cannot call the methods of an error";
                self.wrong(Kind::Type, method.name.span, message);
            }

            let key = (class.name.text.clone(), method.name.text.clone());
            if let Some(head) = self.methods.get(&key).cloned() {
                self.function_for_python(method, &head);
            }
        }
    }

    /// Checks the methods that a trait gives to the types which Python uses.
    fn trait_for_python(&mut self, one: &Trait) {
        let contract = &one.name.text;
        for method in one.methods.iter().filter(|method| is_public(&method.name.text)) {
            let of_type = |of: &String| (of.clone(), method.name.text.clone());
            let takes_it = |of: &&String| {
                let has_trait = self.kept.get(*of).is_some_and(|kept| kept.contains(contract));
                has_trait && !self.methods.contains_key(&of_type(of))
            };

            let types: Vec<String> = self.pythons.iter().filter(takes_it).cloned().collect();
            let Some(head) = self.methods.get(&of_type(contract)).cloned() else {
                continue;
            };
            if types.is_empty() {
                continue;
            }

            self.function_for_python(method, &head);
            let frozen = types.iter().find(|of| self.enums.contains_key(*of));
            if let (Some(of), Some(Mode::Mutable)) = (frozen, head.receiver) {
                let message = format!("a `{of}` of Python never changes, and has this trait");
                self.wrong(Kind::Type, method.name.span, message);
            }
        }
    }

    /// Checks that a type which Python uses gets no method from a trait of another file, whose lines are
    /// not known here.
    fn has_near_traits(&mut self, of: &Name) {
        let kept = self.kept.get(&of.text).cloned().unwrap_or_default();
        for contract in kept.iter().filter(|one| one.contains("::")) {
            let given = self.traits.get(contract).map(|one| one.given.clone()).unwrap_or_default();
            let is_own = |name: &String| {
                self.methods.contains_key(&(of.text.clone(), name.clone())) || !is_public(name)
            };
            let Some(first) = given.iter().find(|name| !is_own(name)) else {
                continue;
            };

            let message =
                format!("Python does not get `{first}`, which a trait of another file gives");
            let means = format!("write it in `{}`, too", of.text);
            self.wrong_type(of.span, message, &means, format!("def {first}(self):"));
        }
    }

    /// Checks what a function takes, gives and raises.
    fn function_for_python(&mut self, function: &Function, head: &Head) {
        if function.is_async {
            let message = "Python cannot call an exported async function".to_owned();
            let (span, help) = (function.name.span, "export a synchronous function");
            self.wrong_type(span, message, help, "def".to_owned());
        }

        for (written, param) in function.params.iter().zip(&head.params) {
            if param.ty.is_exception() {
                continue;
            }
            let byte_list = matches!(&param.ty, Type::List(t) if **t == Type::Sized(Size::U8));
            if !byte_list || param.passing.collects() || param.default.is_some() {
                self.goes_to_python(&param.ty, written.ty.name.span);
            }

            self.param_for_python(param, written.ty.name.span);
            self.python_param_name(&written.name);
            self.change_is_seen(param, written.name.span);
        }

        if let Some(gives) = &function.gives {
            self.goes_to_python(&head.gives, gives.name.span);
            self.result_for_python(&function.name.text, head, gives.name.span);
        }

        for error in &function.raises {
            let full = self.full(&error.text);
            if python_exception(&full).or(family(&full)).is_none() && self.errors.contains(&full) {
                self.is_marked(&full, error.span);
            }
            if self.is_taken_error(&error.text) {
                let message = format!("Python has nothing for the error `{}`", error.text);
                let (help, write) = ("raise one of your own", "or raise SomeError(...)");
                self.wrong_type(error.span, message, help, write.to_owned());
            }
        }
    }

    /// Checks that Python sees the effects of a `mutable` parameter.
    fn change_is_seen(&mut self, param: &Param, span: Span) {
        let can_change_inside = match &param.ty {
            Type::Maybe(one) => !matches!(**one, Type::Class(..) | Type::Any(..)),
            Type::List(item) => item.can_change(),
            Type::Dict(_, value) => value.can_change(),
            Type::Tuple(_) | Type::Enum(_) => true,
            _ => false,
        };

        // Only the list or dict of an object can be lent to be changed, which Python sees.
        let is_there = param.is_view && param.ty.has_own_parts();
        if param.mode == Mode::Mutable && can_change_inside && !is_there {
            let message = format!("Python would not see what changes inside of `{}`", param.name);
            let write = format!("-> {}:", param.ty);
            self.wrong_type(span, message, "give the new one back", write);
        }
    }

    /// Checks that Python may use every class in a type.
    fn goes_to_python(&mut self, ty: &Type, span: Span) {
        let ty = ty.held();
        self.separate_keys(ty, span);

        match ty {
            Type::List(item) if **item == Type::Sized(Size::U8) => {
                let message = "Python has the same for this as for bytes".to_owned();
                self.wrong_type(span, message, "take or give these", "bytes".to_owned());
            }

            Type::List(x) | Type::Maybe(x) | Type::Set(x) => self.goes_to_python(x, span),
            Type::Tuple(parts) => parts.iter().for_each(|part| self.goes_to_python(part, span)),
            Type::Dict(key, value) => {
                self.goes_to_python(key, span);
                self.goes_to_python(value, span);
            }

            Type::Enum(one) if !one.members.is_empty() => {
                if self.separate(&one.members, span) {
                    one.members.iter().for_each(|part| self.goes_to_python(part, span));
                }
            }
            Type::Enum(one) => self.is_marked(&one.name, span),

            Type::Class(name, _) if name.is_error => {
                let message =
                    format!("`{}` is an error, and Python can only catch it", short(name));
                self.wrong(Kind::Type, span, message);
            }
            Type::Class(name, _) => self.is_marked(name, span),
            Type::Rust(one) => {
                let message = format!("Python has nothing for a `{}`", one.name());
                self.wrong(Kind::Type, span, message);
            }

            Type::Function(sig) if !sig.raises.is_empty() => self.bad_python_callback(span),
            Type::Iterator(_) => self.wrong(Kind::Type, span, "return list(...) to Python"),
            Type::Param(_) | Type::Any(..) | Type::Function(_) => {
                let message = format!("Python does not give or take {ty} so far");
                let write = "def for_ints(xs: list[int]) -> int:".to_owned();
                self.wrong_type(span, message, "write a function for one type", write);
            }
            _ => {}
        }
    }

    /// Checks that an `export` line shows a class.
    fn is_marked(&mut self, name: &str, span: Span) {
        if name == Type::TEMPLATE {
            let why = "Template cannot cross the Python boundary".to_owned();
            return self.wrong_type(span, why, "make the template inside", "t\"...\"".to_owned());
        }
        if self.pythons.contains(name) || crate::stdlib::python_value(name).is_some() {
            return;
        }
        if is_of_project(name) {
            let message = format!("Python cannot take or give `{}`, a type of Rust", short(name));
            let write = "class Order:".to_owned();
            return self.wrong_type(span, message, "copy what Python needs into a class", write);
        }

        if let Some((module, ty)) = name.strip_prefix(ROOT).and_then(|n| n.rsplit_once("::")) {
            let module = module.replace("::", ".");
            let message = format!("`{ty}` of `std{module}` cannot go to Python");
            let write = "str, int, list or a class of your own".to_owned();
            return self.wrong_type(span, message, "use a type Python knows", write);
        }

        let is_near = name.contains("::");
        let before = if is_near { &[][..] } else { self.shown.as_slice() };
        let before: String = before.iter().map(|one| format!("{one}, ")).collect();

        let message = format!("Python meets `{}` here, and may not use it", short(name));
        let how = if is_near { "show it at the top of its file" } else { "show it, too" };
        let write = format!("export {before}{} to python", short(name));
        self.wrong_type(span, message, how, write);
    }
}
