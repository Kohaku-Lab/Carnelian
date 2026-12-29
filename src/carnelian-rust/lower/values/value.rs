//! Any value.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::names::method_name;
use crate::lower::names::name;
use crate::lower::plan::place;
use crate::lower::values::calls::in_brackets;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, VarId};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// A value, held in the way that costs nothing.
    pub fn value(&mut self, value: &program::Expr) -> Lowered {
        if let Some((_, made)) = self.instead.as_ref().filter(|(at, _)| *at == place(value)) {
            return made.clone();
        }
        self.note_found(value, 2);
        self.worked_out(value)
    }

    /// The same for a value that nothing stands for yet.
    fn worked_out(&mut self, value: &program::Expr) -> Lowered {
        let (expr, rep) = match &value.kind {
            ExprKind::Int(number) => (Expr::Int(*number), Rep::Plain),
            ExprKind::Float(number) => (Expr::Float(*number), Rep::Plain),
            ExprKind::Bool(one) => (Expr::Bool(*one), Rep::Plain),
            ExprKind::Text(text) => (Expr::Text(text.clone()), Rep::Slice),
            ExprKind::Bytes(bytes) => (Expr::Bytes(bytes.clone()), Rep::Slice),
            ExprKind::Const(name) => self.named_value(name, &value.ty),
            ExprKind::Nothing => (Expr::name("None"), Rep::New),
            ExprKind::Some(inner) => (Expr::call("Some", self.owned(inner)), Rep::New),
            ExprKind::Known(inner) => self.known(inner, &value.ty),
            ExprKind::Local(var) => (self.variable(*var), self.reps[*var]),
            ExprKind::Hold { var, value, body } => (self.hold(*var, value, body), Rep::New),

            ExprKind::ToFloat(inner) => (self.float_of(inner), Rep::Plain),
            ExprKind::Widened(inner) => (self.widened(inner, value.span), Rep::Plain),
            ExprKind::Narrowed(inner) => (self.narrowed(inner, &value.ty, value.span), Rep::Plain),
            ExprKind::Arithmetic { op, left, right } if matches!(value.ty, Type::Set(_)) => {
                let (left, right) = (self.read(left), self.read(right));
                (Expr::binary(left, Sign::Op(*op), right), Rep::New)
            }
            ExprKind::Negate(_) | ExprKind::Arithmetic { .. } => {
                (self.arithmetic(value), Rep::Plain)
            }

            ExprKind::Field { .. }
            | ExprKind::Part { .. }
            | ExprKind::Index { .. }
            | ExprKind::Entry { .. } => self.part_of(value),

            ExprKind::Call { .. }
            | ExprKind::CallMethod { .. }
            | ExprKind::Fields { .. }
            | ExprKind::Unit
            | ExprKind::Open(_)
            | ExprKind::AsAny(_)
            | ExprKind::Closure(_)
            | ExprKind::CallValue { .. } => self.called(value),

            ExprKind::Rust(_)
            | ExprKind::Make { .. }
            | ExprKind::Lend(_)
            | ExprKind::Give(_)
            | ExprKind::Builtin { .. }
            | ExprKind::Method { .. } => self.called(value),

            _ => self.decision(value),
        };

        Lowered::new(expr, if value.ty.is_plain() { Rep::Plain } else { rep })
    }

    /// What is in another value.
    fn part_of(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Field { of, name: field } if matches!(of.ty.bare(), Type::Any(..)) => {
                (self.plain(of).method(&name(field), vec![]), Rep::Ref)
            }
            ExprKind::Field { of, name } => (self.field(of, name), Rep::Place),
            ExprKind::Part { of, at } => {
                let of = Box::new(self.plain(of));
                (Expr::Field { of, name: at.to_string() }, Rep::Place)
            }

            ExprKind::Index { of, at } if of.ty == Type::Bytes => {
                let args = vec![self.read(of), self.plain(at), self.line(value.span)];
                let one = self.help(Helper::Item, args).deref();
                (Expr::call("i64::from", one), Rep::Plain)
            }

            ExprKind::Index { of, at } => self.index(of, at, value),
            ExprKind::Entry { of, key } => {
                let args = vec![self.read(of), self.key(key), self.line(value.span)];
                let entry = self.help(Helper::Entry, args);
                (if value.ty.is_plain() { entry.deref() } else { entry }, Rep::Ref)
            }
            _ => unreachable!("only parts of other values come here"),
        }
    }

    /// A variable, or what it refers to where that is small.
    fn variable(&self, var: VarId) -> Expr {
        let name = Expr::Name(self.plan.rust(var));
        match self.derefs.contains(&var) {
            true => name.deref(),
            false => name,
        }
    }

    /// Something that is called.
    fn called(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Call { function, types, is_told, args } => {
                let types = match (&value.ty, function.ends_with("::new")) {
                    (Type::Class(_, args), true) => args,
                    _ if *is_told && !has_loose_number(types, args) => &Vec::new(),
                    _ => types,
                };
                (self.call(function, types, args), Rep::New)
            }

            ExprKind::CallMethod { class, name, of, changes, types, args } => {
                let types = in_brackets(types);
                if let Some(contract) = self.far_trait(class, name) {
                    let function = format!("{contract}::{}{types}", method_name(name));
                    return (self.call_far(function, of, *changes, args), Rep::New);
                }
                self.brings(&of.ty, name);
                let method = format!("{}{types}", method_name(name));
                (self.call_method(&method, of, *changes, args), Rep::New)
            }

            ExprKind::Rust(call) => self.rust_call(call, value.span),
            ExprKind::Make { class, left_out, args } => {
                (self.make(class, &value.ty, left_out, args), Rep::New)
            }
            ExprKind::Fields { class, args } => (self.of_fields(class, args), Rep::New),
            ExprKind::Unit => (Expr::Unit, Rep::Plain),
            ExprKind::Open(inner) => (self.opened(inner), Rep::Ref),
            ExprKind::AsAny(inner) => (self.as_any(inner, &value.ty), Rep::New),
            ExprKind::Closure(one) => (self.closure(one), Rep::New),
            ExprKind::CallValue { of, args } => (self.call_value(of, args), Rep::New),
            ExprKind::Lend(place) => (self.lend(place), Rep::MutRef),
            ExprKind::Give(inner) => (self.owned(inner), Rep::New),

            ExprKind::Builtin { function, args } => self.builtin(*function, args, value.span),
            ExprKind::Method { method, of, args } => self.method(*method, of, args, value.span),
            _ => unreachable!("only calls come here"),
        }
    }

    /// A list, a dict or a text that is made.
    fn collection(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::List(items) => (self.items(items, &value.ty), Rep::New),
            ExprKind::Dict(entries) => (self.entries(entries, &value.ty), Rep::New),
            ExprKind::Set(items) => (self.members(items, &value.ty), Rep::New),
            ExprKind::Tuple(parts) => {
                (Expr::Tuple(parts.iter().map(|part| self.owned(part)).collect()), Rep::New)
            }

            ExprKind::Variant { of, name, args } => (self.variant(of, name, args), Rep::New),
            ExprKind::SetComprehension(made) => (self.set_of(made), Rep::New),
            ExprKind::Slice { of, from, to } => {
                (self.slice(of, from.as_deref(), to.as_deref()), Rep::Slice)
            }
            ExprKind::Join { .. } => (self.joined(value), Rep::New),
            ExprKind::Repeat { of, times } => (self.repeated(of, times), Rep::New),
            ExprKind::Format(pieces) => (self.formatted(pieces), Rep::New),

            ExprKind::Comprehension(made) => (self.block_of(made), Rep::New),
            ExprKind::DictComprehension(made) => (self.dict_of(made), Rep::New),
            ExprKind::Test(test) => (self.test(test), Rep::Plain),
            ExprKind::Sort(sort) => (self.sort(sort, value.span), Rep::Plain),
            ExprKind::Sorted(sort) => (self.sorted(sort, value.span), Rep::New),
            _ => unreachable!("a program with a mistake is not lowered"),
        }
    }

    /// A value that depends on what is true, or on what can be had.
    fn decision(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Contains { of, item } => (self.contains(of, item), Rep::Plain),
            ExprKind::Truth(inner) => (self.truth(inner), Rep::Plain),
            ExprKind::IsNone { of, is_not } => {
                let method = if *is_not { "is_some" } else { "is_none" };
                (self.plain(of).method(method, vec![]), Rep::Plain)
            }
            ExprKind::Not(inner) => (self.plain(inner).turned(), Rep::Plain),
            ExprKind::Logic { op, left, right } => {
                let (left, right) = (self.plain(left), self.plain(right));
                (Expr::binary(left, Sign::Logic(*op), right), Rep::Plain)
            }

            ExprKind::Compare { op, left, right } => (self.compared(*op, left, right), Rep::Plain),
            ExprKind::Choice { condition, yes, no } => {
                let (condition, yes) = match self.yes_if_some(condition, yes) {
                    Some(asked) => asked,
                    None => (self.plain(condition), self.owned(yes)),
                };
                let (condition, yes) = (Box::new(condition), Box::new(yes));
                let no = Box::new(self.owned(no));
                (Expr::Choose { condition, yes, no }, Rep::New)
            }

            ExprKind::Handled { call, raises, how, exit } => {
                let made = self.handled(call, raises, (how, *exit), value.span);
                match &call.kind {
                    ExprKind::Rust(one) if one.raises => self.given(made, &one.gives, value.span),
                    _ => (made, Rep::New),
                }
            }
            ExprKind::Leave(how, exit) => (self.leave(how, *exit, value.span), Rep::New),
            _ => self.collection(value),
        }
    }

    /// A value that can be kept.
    pub fn owned(&mut self, value: &program::Expr) -> Expr {
        if let ExprKind::Method { method: Method::Get, of, args } = &value.kind {
            if args.len() == 1 && !value.ty.is_plain() {
                self.note_found(value, 1);
                return self.found_copy(of, &args[0]);
            }
        }
        let made = self.value(value);

        // A variable that is not needed again can be given away.
        match made.rep == Rep::Place && self.plan.is_last(value) {
            true => made.expr,
            false => self.kept(made, value),
        }
    }

    /// A value that is only looked at.
    pub fn read(&mut self, value: &program::Expr) -> Expr {
        if let ExprKind::Open(inner) = &value.kind {
            return self.opened(inner);
        }
        if let (Type::Maybe(inner), false) = (&value.ty, value.ty.is_plain()) {
            return self.read_maybe(value, inner);
        }
        match value.ty {
            Type::Any(..) => self.read_any(value),
            _ => self.value(value).read(),
        }
    }

    /// A value as it comes.
    pub fn plain(&mut self, value: &program::Expr) -> Expr {
        self.value(value).expr
    }

    /// `{ let var = value; body }`.
    fn hold(&mut self, var: VarId, value: &program::Expr, body: &program::Expr) -> Expr {
        let (span, name) = (value.span, self.plan.rust(var));
        let kind = StmtKind::Let { mutable: false, name, ty: None, value: Some(self.owned(value)) };
        let mut lines = vec![Stmt { kind, span }];

        // One block is enough for several values.
        let last = match self.owned(body) {
            Expr::Block { body, value } => {
                lines.extend(body);
                value
            }
            last => Box::new(last),
        };
        Expr::Block { body: lines, value: last }
    }

    /// `of.field`.
    fn field(&mut self, of: &program::Expr, field: &str) -> Expr {
        Expr::Field { of: Box::new(self.plain(of)), name: name(field) }
    }

    /// A call of a helper, which the file then needs.
    pub fn help(&mut self, helper: Helper, args: Vec<Expr>) -> Expr {
        self.needs(helper);
        Expr::Help { helper, args }
    }

    /// The number of the line at `span`, for a message.
    pub fn line(&self, span: Span) -> Expr {
        Expr::Line((!self.stands_alone).then(|| self.file.place(span.start).line))
    }
}

/// Whether one of these numbers would get a size of its own, where an open type is all that Rust knows.
fn has_loose_number(types: &[Type], args: &[program::Expr]) -> bool {
    let mut is_there = false;
    for arg in args {
        arg.walk(&mut |one| is_there |= matches!(one.kind, ExprKind::Int(_)));
    }
    is_there && types.iter().any(|ty| ty.has(&|one| *one == Type::Int))
}
