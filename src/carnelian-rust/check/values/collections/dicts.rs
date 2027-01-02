//! Dicts that are written out, and their entries.

use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::diagnostics::{Diagnostic, Kind, Repair};
use crate::program::{Comprehension, Expr, ExprKind};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::builtins::Function;
use crate::types::Type;

/// Whether every written item has this shape. Stored values already have their own types.
fn rows_are(source: &tree::Expr, shape: fn(&tree::ExprKind) -> bool) -> bool {
    use tree::ExprKind::{Choice, Comprehension, List, Tuple};
    match &source.kind {
        List(rows) | Tuple(rows) => rows.iter().all(|row| shape(&row.kind)),
        Comprehension(one) => shape(&one.element.kind),
        Choice { yes, no, .. } => rows_are(yes, shape) && rows_are(no, shape),
        _ => false,
    }
}

/// A destination describes the two values, not the container that supplies them.
pub(super) fn pair_hint(source: &tree::Expr, wanted: Option<&Type>) -> Option<Type> {
    let Some(Type::Dict(key, value)) = wanted else { return None };
    let pair = if rows_are(source, |row| matches!(row, tree::ExprKind::Tuple(_))) {
        Type::Tuple(vec![(**key).clone(), (**value).clone()])
    } else if key == value && rows_are(source, |row| matches!(row, tree::ExprKind::List(_))) {
        Type::List(key.clone())
    } else {
        return None;
    };
    Some(Type::List(Box::new(pair)))
}

/// A mixed list can give two differently typed values when written as a tuple instead.
pub(super) fn suggest_pairs(source: &tree::Expr, found: &mut [Diagnostic]) {
    let tree::ExprKind::List(rows) = &source.kind else { return };
    let pair = |row: &tree::Expr| {
        let tree::ExprKind::List(values) = &row.kind else { return None };
        let [key, value] = values.as_slice() else { return None };
        Some(format!("({}, {})", write_value(key), write_value(value)))
    };
    let Some(pairs) = rows.iter().map(pair).collect::<Option<Vec<_>>>() else { return };
    if let Some(wrong) = found.iter_mut().find(|d| rows.iter().any(|row| row.span == d.span)) {
        let means = "a list has one item type; use tuples for unlike keys and values".into();
        let write = format!("dict([{}])", pairs.join(", "));
        wrong.repairs.insert(0, Repair { means, write, edit: None });
    }
}

impl Checker {
    /// A new dictionary with a single value shared by all its keys.
    pub fn dict_from_keys(&mut self, written: Written) -> (ExprKind, Type) {
        let args = written.args;
        let span = written.call.span;
        if !(1..=2).contains(&args.len())
            || args.iter().any(|arg| arg.name.is_some())
            || written.brackets.is_some()
        {
            let why = "`dict.fromkeys` takes keys and an optional value".to_owned();
            self.wrong_type(span, why, "give them in order", "dict.fromkeys(keys, value)".into());
            return self.not_called(args);
        }

        let (k, v) = match written.wanted {
            Some(Type::Dict(k, v)) => (Some(k.as_ref()), Some(v.as_ref())),
            _ => (None, None),
        };

        let input = &args[0].value;
        let pair = if let (Some(ty), tree::ExprKind::List(keys)) = (k, &input.kind) {
            let list = Type::List(Box::new(ty.clone()));
            let hint = keys.is_empty().then_some(&list);
            let (source, part) = self.iteration_input(input, hint).items(self, input, None);
            Some(self.every_item(source, &part, input.span))
        } else {
            self.input_items(input)
        };

        let Some((each, key)) = pair else { return self.broken() };
        self.need_key(&key.ty, key.span);
        let value = match args.get(1) {
            Some(arg) => self.value_as(&arg.value, v),
            None => {
                let (kind, ty) = self.nothing(v);
                Expr { kind, ty, span }
            }
        };

        let value = self.fit(value, v.unwrap_or(&Type::Broken));
        if value.ty.has_own_parts() || matches!(value.ty, Type::Own(_)) {
            let why = "the same value cannot be owned by every key".to_owned();
            self.wrong_type(span, why, "make each value", "{k: make() for k in keys}".into());
            return self.broken();
        }
        let ty = Type::Dict(Box::new(key.ty.clone()), Box::new(value.ty.clone()));
        let list = Type::List(Box::new(key.ty.clone()));
        let made = Comprehension { together: false, each, element: key };
        let kind = ExprKind::Comprehension(Box::new(made));
        let args = vec![Expr { kind, ty: list, span: input.span }, value];
        (ExprKind::Builtin { function: Function::FromKeys, args }, ty)
    }

    /// `{key: value}`.
    pub fn dict(
        &mut self,
        entries: &[(tree::Expr, tree::Expr)],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let (key, value) = match wanted {
            Some(Type::Dict(key, value)) => (Some(key.as_ref()), Some(value.as_ref())),
            _ => (None, None),
        };
        self.dictionary(entries, key, value, span)
    }

    /// A membership test can supply a key type without changing the types of any values.
    pub(in crate::check::values) fn dictionary(
        &mut self,
        entries: &[(tree::Expr, tree::Expr)],
        key_type: Option<&Type>,
        value_type: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let (mut keys, mut values) = (Vec::new(), Vec::new());
        for (key, value) in entries {
            keys.push(self.element_value(key, key_type));
            values.push(self.element_value(value, value_type));
        }

        if self.missing_value(&keys, "dict") || self.missing_value(&values, "dict") {
            return self.broken();
        }
        let key = key_type.cloned().or_else(|| self.common(&keys));
        let value = value_type.cloned().or_else(|| self.common(&values));
        let Some((key, value)) = key.zip(value) else {
            let message = "nothing says what this dict holds".to_owned();
            let write = "d: dict[str, int] = {}".to_owned();
            self.wrong_type(span, message, "say it with the name", write);
            let missing = Box::new(Type::Broken);
            return (ExprKind::Broken, Type::Dict(missing.clone(), missing));
        };
        self.need_key(&key, span);

        let entries = keys.into_iter().zip(values);
        let entries = entries
            .map(|(one, held)| {
                (self.entry(one, &key, "the keys are"), self.entry(held, &value, "the dict holds"))
            })
            .collect();
        (ExprKind::Dict(entries), Type::Dict(Box::new(key), Box::new(value)))
    }

    /// A key or a value of a dict, where `wanted` belongs. `what` begins the message.
    fn entry(&mut self, value: Expr, wanted: &Type, what: &str) -> Expr {
        let value = self.fit(value, wanted);
        if *wanted == Type::Broken || wanted.takes(&value.ty) && value.ty != Type::None {
            return value;
        }

        let message = if *wanted == Type::None {
            "a dict needs a value here".to_owned()
        } else {
            format!("{what} {wanted}, and this is {}", value.ty)
        };
        self.wrong(Kind::Type, value.span, message);
        self.broken_at(value.span)
    }

    /// `of[key]`, where `of` is a dict.
    pub fn at_key(&mut self, of: Expr, key: &tree::Expr) -> (ExprKind, Type) {
        let Type::Dict(wanted, value) = of.ty.clone() else {
            return self.broken();
        };

        let key = self
            .expected(key, &wanted, |given| format!("the keys are {wanted}, and this is {given}"));
        self.infer_member(&of, &key);
        (ExprKind::Entry { of: Box::new(of), key: Box::new(key) }, *value)
    }
}
