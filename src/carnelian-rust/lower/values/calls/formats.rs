//! Texts with values in them, and what is printed.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign};
use crate::lower::statements::parts;
use crate::lower::values::calls::best::better;
use crate::lower::values::Rep;
use crate::program::{self, Op, Piece, Spec};
use crate::types::Type;

impl Lowerer<'_> {
    /// `f"..."`.
    pub fn formatted(&mut self, pieces: &[Piece]) -> Expr {
        let texts = pieces.iter().map(|piece| match piece {
            Piece::Text(text) => Some(text.as_str()),
            Piece::Value { .. } => None,
        });
        if let Some(texts) = texts.collect::<Option<Vec<&str>>>() {
            return Expr::Text(texts.concat()).method("to_owned", vec![]);
        }

        let mut template = Template::default();
        for piece in pieces {
            match piece {
                Piece::Text(text) => template.text(text),
                Piece::Value { value, spec } => {
                    let (value, spec) = self.with_spec(value, spec);
                    template.value(value, &spec);
                }
            }
        }
        template.finish(false)
    }

    /// Texts or lists, one behind the other.
    pub fn joined(&mut self, value: &program::Expr) -> Expr {
        if let program::ExprKind::Join { left, right } = &value.kind {
            if value.ty != Type::Str {
                return self.join_lists(left, right, value.span);
            }
        }

        let mut template = Template::default();
        for part in parts(value) {
            match &part.kind {
                program::ExprKind::Text(text) => template.text(text),
                _ => template.value(self.plain(part), ""),
            }
        }
        template.finish(false)
    }

    /// A text or a list, several times behind each other.
    pub fn repeated(&mut self, of: &program::Expr, times: &program::Expr) -> Expr {
        if of.ty != Type::Str {
            let args = vec![self.read(of), self.plain(times)];
            return self.help(Helper::Repeat, args);
        }

        let is_settled = self.plan.ints.is_settled(times);
        let times = match self.plain(times) {
            Expr::Int(number) => Expr::Int(number.max(0)),
            times => better("max", (is_settled, times), (false, Expr::Int(0))).cast("usize"),
        };
        self.plain(of).method("repeat", vec![times])
    }

    /// `print(args)`.
    pub fn printed(&mut self, args: &[program::Expr]) -> Expr {
        let mut template = Template::default();

        for (at, arg) in args.iter().enumerate() {
            if at > 0 {
                template.text(" ");
            }

            match &arg.kind {
                program::ExprKind::Text(text) => template.text(text),
                program::ExprKind::Format(pieces) => match self.formatted(pieces) {
                    Expr::Format { template: inner, args, .. } => template.add(&inner, args),
                    other => template.value(other, ""),
                },
                _ => template.value(self.shown(arg), ""),
            }
        }
        template.finish(true)
    }

    /// Prints values once with the separator and end in the order the caller gave them.
    pub fn print_with(&mut self, args: &[program::Expr], end_first: bool) -> Expr {
        let (values, options) = args.split_at(args.len() - 2);
        let parts = values.iter().map(|arg| self.shown(arg).borrow()).collect();
        let values = Expr::Array(parts).borrow();
        let options = [self.read(&options[0]), self.read(&options[1])];
        let [first, last] = options;
        self.help(Helper::PrintWith, vec![values, first, last, Expr::Bool(end_first)])
    }

    /// A value that Rust writes the way Python does.
    pub fn shown(&mut self, value: &program::Expr) -> Expr {
        if matches!(&value.ty, Type::Maybe(inner) if **inner == Type::Str) {
            return self.read(value).method("unwrap_or", vec![Expr::Text("None".to_owned())]);
        }
        if crate::lower::values::calls::has_bytes(&value.ty) {
            return self.shown_bytes(value);
        }

        if value.ty.bare().union().is_some() || matches!(value.ty, Type::Maybe(_)) {
            self.is_shown(&value.ty);
            let made = self.value(value);
            let arg = if made.rep == Rep::Ref { made.expr } else { made.expr.borrow() };
            if value.ty.bare().union().is_some() {
                self.needs(Helper::Shown);
                return Expr::call("crn::Shown::shown", arg);
            }
            return self.help(Helper::Repr, vec![arg]);
        }

        if matches!(value.ty, Type::Distinct(..))
            || value.ty.key().is_some_and(|name| self.errors.contains(name))
        {
            return self.plain(value);
        }
        if let Type::Rust(_) = value.ty {
            return self.read(value);
        }
        if let Type::Param(_) = value.ty {
            self.needs(Helper::Shown);
            return Expr::call("crn::Shown::shown", self.read(value));
        }

        if !value.ty.has_text() {
            self.is_shown(&value.ty);
            let arg = self.shown_item(value);
            return self.help(Helper::Repr, vec![arg]);
        }

        let plain = self.plain(value);
        match value.ty {
            Type::Float => self.help(Helper::FloatText, vec![plain]),
            Type::Bool => self.help(Helper::BoolText, vec![plain]),
            _ => plain,
        }
    }

    /// Notes what a value of this type needs to be written.
    pub fn is_shown(&mut self, ty: &Type) {
        match ty {
            Type::List(item) | Type::Maybe(item) => self.is_shown(item),
            Type::Dict(key, value) => {
                self.needs(Helper::ReprDict);
                self.is_shown(key);
                self.is_shown(value);
            }

            Type::Set(item) => {
                self.needs(Helper::ReprSet);
                self.is_shown(item);
            }
            Type::Tuple(parts) => {
                self.needs(Helper::ReprTuple);
                parts.iter().for_each(|part| self.is_shown(part));
            }

            Type::BigInt => self.needs(Helper::ReprBigInt),
            Type::Bytes => self.needs(Helper::ReprBytes),
            Type::Sized(_) => self.needs(Helper::ReprSized),
            Type::Distinct(name, base) => {
                self.needs(Helper::Repr);
                self.shown_distinct.insert(crate::lower::names::type_name(name));
                self.is_shown(base);
            }

            Type::Enum(one) if self.shown.insert(one.name.clone()) => {
                self.needs(Helper::Repr);
                let all = self.variants.iter().filter(|((of, _), _)| *of == one.name);
                let parts: Vec<Type> =
                    all.flat_map(|(_, parts)| parts).map(|part| part.ty.clone()).collect();
                parts.iter().for_each(|part| self.is_shown(part));
            }

            Type::Class(name, args) if self.shown.insert(name.clone()) => {
                args.iter().for_each(|arg| self.is_shown(arg));
                self.needs(Helper::Repr);
                let fields = self.fields.get(name).cloned().unwrap_or_default();
                fields.iter().for_each(|field| self.is_shown(field));
            }
            _ => {}
        }
    }

    /// The representation requested by `!r` or `=`.
    fn represented(&mut self, value: &program::Expr) -> Expr {
        if value.ty == Type::None {
            return Expr::Text("None".to_owned());
        }
        let ty = value.ty.bare();
        if ty.union().is_none() && !matches!(ty, Type::Str | Type::Distinct(..)) {
            return self.shown(value);
        }

        self.is_shown(&value.ty);
        let is_plain = matches!(value.ty, Type::Maybe(_)) || value.ty.is_plain();
        let item = if is_plain { self.read(value).borrow() } else { self.read(value) };
        self.help(Helper::Repr, vec![item])
    }

    /// A value and how Rust has to write it, for what stands behind its `:`.
    fn with_spec(&mut self, value: &program::Expr, spec: &Spec) -> (Expr, String) {
        let is_number = !spec.repr && value.ty.is_number();
        let is_plain_int = matches!(value.ty, Type::Int | Type::BigInt) && spec.digits.is_none();

        // The number itself.
        let mut text = match spec.digits {
            None if spec.repr => self.represented(value),
            None => self.shown(value),
            Some(digits) => {
                let mut number = match value.ty {
                    Type::Int | Type::BigInt => self.float_of(value),
                    _ => self.plain(value),
                };

                if spec.is_percent {
                    number = Expr::binary(number, Sign::Op(Op::Multiply), Expr::Float(100.0));
                }
                self.help(Helper::Fixed, vec![number, Expr::Int(digits as i64)])
            }
        };

        let mut is_fixed = spec.digits.is_some();
        if spec.is_grouped {
            if is_plain_int || is_fixed {
                text = text.method("to_string", vec![]);
            }
            text = self.help(Helper::Grouped, vec![text.borrow()]);
            is_fixed = false;
        }

        if spec.is_percent {
            text = Expr::Format { prints: false, template: "{}%".to_owned(), args: vec![text] };
            is_fixed = false;
        }
        if spec.width == 0 {
            return (text, String::new());
        }

        if spec.has_zeros {
            if is_plain_int {
                return (text, format!("0{}", spec.width));
            }
            let text = if is_fixed { text.method("to_string", vec![]) } else { text };
            let args = vec![text.borrow(), Expr::Int(spec.width as i64)];
            return (self.help(Helper::Zeros, args), String::new());
        }
        let fill = spec.fill.map_or(String::new(), String::from);
        let align = spec.align.unwrap_or(if is_number { '>' } else { '<' });
        (text, format!("{fill}{align}{}", spec.width))
    }
}

/// The first argument of `format!`, and the others.
#[derive(Default)]
struct Template {
    text: String,
    args: Vec<Expr>,
}

impl Template {
    /// Adds a text as it is.
    fn text(&mut self, text: &str) {
        self.text += &text.replace('{', "{{").replace('}', "}}");
    }

    /// Adds a value. A name stands in the template itself, but not one with a path.
    fn value(&mut self, value: Expr, spec: &str) {
        let mark = if spec.is_empty() { "" } else { ":" };

        match value {
            Expr::Name(name) if name != "self" && !name.contains(['#', ':']) => {
                self.text += &format!("{{{name}{mark}{spec}}}");
            }
            value => {
                self.text += &format!("{{{mark}{spec}}}");
                self.args.push(value);
            }
        }
    }

    /// Adds what another template says.
    fn add(&mut self, text: &str, args: Vec<Expr>) {
        self.text += text;
        self.args.extend(args);
    }

    /// The whole call.
    fn finish(self, prints: bool) -> Expr {
        Expr::Format { prints, template: self.text, args: self.args }
    }
}
