//! Collecting positional and named arguments for starred parameters.

use std::collections::HashSet;

use crate::check::checker::{Checker, Head};
use crate::check::declarations::Choice;
use crate::check::values::calls::Given;
use crate::diagnostics::Kind;
use crate::program::{self, ExprKind, Passing, VarId};
use crate::source::Span;
use crate::syntax::tree::{Arg, Expr, ExprKind as Written, Name};
use crate::syntax::write_value;
use crate::types::{short, Type};

/// The additional arguments in each of the two collections.
#[derive(Default)]
struct Extras {
    positional: Vec<(bool, Expr)>,
    named: Vec<(bool, Expr)>,
    seen: HashSet<String>,
}

impl Checker {
    /// Binds arguments by position and name, giving starred parameters their collections.
    pub fn arguments(
        &mut self,
        key: &(Option<String>, String),
        head: &Head,
        choice: Choice,
        args: &[Arg],
        span: Span,
    ) -> Given {
        let plain = head.params.iter().all(|p| p.passing == Passing::Either);
        if plain && !args.iter().any(unpacks) {
            return self.fixed_args(key, head, choice, args, span);
        }

        let name = short(&key.1);
        let mut extra = Extras::default();
        let mut bound = Vec::new();
        let mut args = expanded(args);
        let groups = self.positional_slots(&mut args, head, name, span);
        let positional = args.iter().take_while(|arg| !named(arg)).count();
        self.positions(name, head, &args[..positional], &mut extra, &mut bound);
        self.keywords(name, head, &args[positional..], &mut extra, &mut bound);

        let dynamic = extra.named.iter().any(|(star, _)| *star);
        for param in head.params.iter().filter(|p| p.passing.collects()) {
            let dict = param.passing == Passing::Options;
            let parts = if dict { &mut extra.named } else { &mut extra.positional };
            let value = packed(dict, std::mem::take(parts), span);
            let name = Some(Name { text: param.name.clone(), span: value.span });
            bound.push(Arg { name, value });
        }

        let mut given = self.fixed_args(key, head, choice, &bound, span);
        if dynamic {
            check_options(head, &mut given);
        }
        self.hold_groups(&mut given, groups);
        given
    }

    /// Evaluate each spread after preceding arguments and before any later ones.
    fn hold_groups(&mut self, given: &mut Given, groups: Vec<(usize, VarId, program::Expr)>) {
        let mut start = 0;
        let mut saved = std::mem::take(&mut given.waiting).into_iter().peekable();
        for (at, var, source) in groups {
            let Type::Tuple(parts) = &source.ty else { continue };
            for i in 0..parts.len() {
                self.names.remove(&format!("spread.{var}.item{i}"));
            }

            while saved.peek().is_some_and(|(_, e)| e.span.start < source.span.start) {
                given.waiting.extend(saved.next());
            }

            for part in given.args.iter_mut().take(at).skip(start) {
                if part.may_act_or_stop() && !matches!(part.kind, ExprKind::Lend(_)) {
                    given.waiting.push(self.save_argument("item", part, false));
                }
            }
            start = at + parts.len();
            given.waiting.push((var, source));
        }
        given.waiting.extend(saved);
    }

    /// Keeps effects in call order even when named arguments alternate with extra options.
    pub(super) fn packed_order(
        &mut self,
        head: &Head,
        written: &[Arg],
        args: &mut [program::Expr],
        omitted: &[usize],
    ) -> Vec<(VarId, program::Expr)> {
        let positional = written.iter().take_while(|arg| arg.name.is_none()).count();
        let mut active = Vec::new();
        for (at, (arg, param)) in args.iter_mut().zip(&head.params).enumerate() {
            let position = usize::from(at >= positional && param.passing != Passing::Args);
            let parts = match (param.passing.collects(), arg) {
                (true, program::Expr { kind: ExprKind::Spread(parts), .. }) => parts.as_mut_slice(),
                (_, other) => std::slice::from_mut(other),
            };

            for part in parts {
                let reads = param.passing.collects()
                    && !matches!(part.kind, ExprKind::List(_) | ExprKind::Dict(_));
                if reads || (part.may_act_or_stop() && !matches!(part.kind, ExprKind::Lend(_))) {
                    let when =
                        if omitted.contains(&at) { (2, at) } else { (position, part.span.start) };
                    active.push((when, param.name.as_str(), part, reads));
                }
            }
        }
        if active.iter().map(|(at, ..)| at).is_sorted() {
            return Vec::new();
        }

        active.sort_by_key(|(at, ..)| *at);
        let mut waiting = Vec::new();
        for (i, (_, name, part, reads)) in active.into_iter().enumerate() {
            let name = format!("{name}_{i}");
            waiting.push(self.save_argument(&name, part, reads));
        }
        waiting
    }

    /// Assigns positional values and keeps the others for `*args`.
    fn positions(
        &mut self,
        name: &str,
        head: &Head,
        args: &[Arg],
        extra: &mut Extras,
        bound: &mut Vec<Arg>,
    ) {
        let count = head.params.iter().take_while(|p| p.passing == Passing::Either).count();
        let collects = head.params.iter().any(|p| p.passing == Passing::Args);
        for (at, arg) in args.iter().enumerate() {
            let span = arg.value.span;

            if let Written::Unpacked { value, .. } = &arg.value.kind {
                if at < count || !collects {
                    let source = write_value(value);
                    let items = (0..count.saturating_sub(at)).map(|i| format!("{source}[{i}]"));
                    let call = format!("{name}({})", items.collect::<Vec<_>>().join(", "));
                    let message = format!("`*{source}` cannot fill fixed parameters of `{name}`");
                    self.wrong_type(span, message, "give each argument", call);
                } else {
                    extra.positional.push((true, (**value).clone()));
                }
                continue;
            }

            if at < count {
                bound.push(arg.clone());
                continue;
            }
            if collects {
                let kind = Written::List(vec![arg.value.clone()]);
                extra.positional.push((false, Expr { kind, span }));
                continue;
            }

            if let Some(param) = head.params.get(at).filter(|p| p.passing == Passing::Keyword) {
                let message = format!("`{}` must be given by name", param.name);
                let write = format!("{}={}", param.name, write_value(&arg.value));
                self.wrong_type(span, message, "name the argument", write);
            } else {
                let message = format!("`{name}` takes only {count} positional arguments");
                self.wrong(Kind::Type, span, message);
            }
        }
    }

    /// Assigns named values and keeps the others for `**options`.
    fn keywords(
        &mut self,
        name: &str,
        head: &Head,
        args: &[Arg],
        extra: &mut Extras,
        bound: &mut Vec<Arg>,
    ) {
        let collects = head.params.iter().any(|p| p.passing == Passing::Options);
        for arg in args {
            let span = arg.value.span;

            if let Written::Unpacked { value, .. } = &arg.value.kind {
                if !collects {
                    let source = write_value(value);
                    let entries = head.params.iter().filter(|p| !p.passing.collects());
                    let entries = entries.map(|p| format!("{0}={source}[\"{0}\"]", p.name));

                    let call = format!("{name}({})", entries.collect::<Vec<_>>().join(", "));
                    let message = format!("`**{source}` cannot fill fixed parameters of `{name}`");
                    self.wrong_type(span, message, "name each argument", call);
                } else {
                    extra.named.push((true, (**value).clone()));
                }
                continue;
            }

            let Some(key) = &arg.name else { continue };
            let found = head.params.iter().find(|p| p.name == key.text);
            if found.is_some_and(|p| !p.passing.collects()) || found.is_none() && !collects {
                bound.push(arg.clone());
                continue;
            }

            if !collects {
                let message =
                    format!("`{}` collects positional values, not a named argument", key.text);
                let write = format!("*{}", write_value(&arg.value));
                self.wrong_type(span, message, "give the items", write);
                continue;
            }
            if !extra.seen.insert(key.text.clone()) {
                self.wrong(Kind::Type, key.span, format!("`{}` is given twice", key.text));
                continue;
            }

            let key = Expr { kind: Written::Text(key.text.clone()), span: key.span };
            let kind = Written::Dict(vec![(key, arg.value.clone())]);
            extra.named.push((false, Expr { kind, span }));
        }
    }
}

/// What an expansion contributes before the following argument runs.
pub(super) fn snapshot(value: program::Expr) -> program::Expr {
    let (span, ty) = (value.span, value.ty.clone());
    program::Expr { kind: ExprKind::Spread(vec![value]), ty, span }
}

/// The list or dictionary of extra values, including the empty case.
fn packed(dict: bool, parts: Vec<(bool, Expr)>, call: Span) -> Expr {
    let span = parts.first().map_or(call, |(_, part)| part.span);
    let kind = match (dict, parts.is_empty()) {
        (false, true) => Written::List(Vec::new()),
        (true, true) => Written::Dict(Vec::new()),
        _ => Written::Expanded { dict, parts },
    };
    Expr { kind, span }
}

/// Marks dictionaries whose keys have to be checked at the call site.
fn check_options(head: &Head, given: &mut Given) {
    let reserved = head.params.iter().filter(|p| !p.passing.collects()).map(|p| p.name.clone());
    let reserved: Vec<String> = reserved.collect();

    for (param, arg) in head.params.iter().zip(&mut given.args) {
        if let (Passing::Options, ExprKind::Spread(parts)) = (param.passing, &mut arg.kind) {
            let (parts, reserved) = (std::mem::take(parts), reserved.clone());
            arg.kind = ExprKind::Options { parts, reserved };
        }
    }
}

/// Whether an argument gives more than one value.
pub(super) fn unpacks(arg: &Arg) -> bool {
    matches!(arg.value.kind, Written::Unpacked { .. })
}

/// Whether the argument gives values by name.
fn named(arg: &Arg) -> bool {
    arg.name.is_some() || matches!(arg.value.kind, Written::Unpacked { dict: true, .. })
}

/// Expands written lists, tuples and dictionaries before binding fixed positions.
pub(super) fn expanded(args: &[Arg]) -> Vec<Arg> {
    let mut all = Vec::new();
    for arg in args {
        if let Written::Unpacked { dict, value } = &arg.value.kind {
            match (&value.kind, dict) {
                (Written::List(items) | Written::Tuple(items), false) => {
                    all.extend(items.iter().cloned().map(|value| Arg { name: None, value }));
                    continue;
                }
                (Written::Dict(entries), true)
                    if entries.iter().all(|(k, _)| matches!(k.kind, Written::Text(_))) =>
                {
                    for (key, value) in entries {
                        if let Written::Text(text) = &key.kind {
                            let name = Some(Name { text: text.clone(), span: key.span });
                            all.push(Arg { name, value: value.clone() });
                        }
                    }
                    continue;
                }
                _ => {}
            }
        }
        all.push(arg.clone());
    }

    all.sort_by_key(named);
    all
}
