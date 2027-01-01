//! A `try` with a single call, where each `except` stands right where the error comes.

use crate::form::inline::holds;
use crate::form::plain::flow::errors::tried;
use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{Caught, Line, Step, Way};

impl<'a> Plain<'a> {
    /// The lines of each `except` stand where the error of a single call comes to them, and the rest of the `try` where
    /// there is none.
    pub(super) fn direct(
        &mut self,
        number: usize,
        body: &[Line],
        handlers: &'a [Caught],
        lines: &[Stmt],
    ) -> Option<Vec<StmtKind>> {
        let call = single(number, body)?;
        let Step::Try { error, .. } = &body[call].step else { return None };

        let at = lines.iter().position(|line| matches!(line.kind, StmtKind::Match { .. }))?;
        let StmtKind::Match { takes, subject, arms, .. } = &lines[at].kind else { return None };
        let [ok, failed] = arms.as_slice() else { return None };

        let pattern = success(takes.as_deref(), ok)?;
        let good = Arm { pattern, guard: None, body: lines[at + 1..].to_vec() };
        let ways: Vec<Arm> = handlers.iter().flat_map(|one| self.handler(number, one)).collect();

        // One that is for the very error of the call has it by its own name.
        let mut bad = match (ways.as_slice(), handlers) {
            ([way], [handler]) if self.errors_in(*error) == handler.errors => {
                let pattern = format!("Err({})", self.names.of(handler.into));
                Arm { pattern, guard: None, body: way.body.clone() }
            }
            _ => Arm { body: arriving(&tried(number), &failed.body, &ways)?, ..failed.clone() },
        };

        let mut before = lines[..at].to_vec();
        let subject = result(&mut before, subject);
        let gone = self.gone(&before, &subject, &body[..=call])?;
        let gone = gone.into_iter().map(|kind| Stmt { kind, span: lines[at].span });
        let first = usize::from(bad.body.first().is_some_and(only_named));
        bad.body.splice(first..first, gone);

        let short = matches!(handlers, [handler] if handler.fallback);
        let kind = short.then(|| fallback(&subject, &good, &bad)).flatten().unwrap_or_else(|| {
            StmtKind::Match {
                takes: None,
                subject,
                arms: vec![good, bad],
                at: Some(lines[at].span),
            }
        });
        if before.is_empty() {
            return Some(vec![kind]);
        }
        before.push(self.at_hand(kind));
        Some(vec![StmtKind::Value(Expr::block(before, Expr::Unit))])
    }
}

/// A single assignment in both arms of a fallback, keeping the alternative lazy.
fn fallback(subject: &Expr, good: &Arm, bad: &Arm) -> Option<StmtKind> {
    let [Stmt { kind: StmtKind::Assign { place, value: Expr::Name(name) }, .. }] =
        good.body.as_slice()
    else {
        return None;
    };
    let (last, before) = bad.body.split_last()?;
    let StmtKind::Assign { place: other, value } = &last.kind else { return None };
    if good.pattern != format!("Ok({name})") || !place.is_the_place(other) {
        return None;
    }

    let value = match (before, value) {
        ([], value) => value,
        (
            [Stmt { kind: StmtKind::Let { name, value: Some(value), .. }, .. }],
            Expr::Name(taken),
        ) if name == taken => value,
        _ => return None,
    };

    let value = match value {
        Expr::Int(_) | Expr::Bool(_) | Expr::Float(_) => {
            subject.clone().method("unwrap_or", vec![value.clone()])
        }
        _ if in_closure(value) => {
            let other = Expr::Closure { params: vec!["_".into()], value: Box::new(value.clone()) };
            subject.clone().method("unwrap_or_else", vec![other])
        }
        _ => return None,
    };
    Some(StmtKind::Assign { place: place.clone(), value })
}

/// A plain expression without an exit, a suspension or an opaque Rust fragment.
fn in_closure(value: &Expr) -> bool {
    !matches!(value, Expr::Await(_) | Expr::Try(_) | Expr::Return(_) | Expr::Written(_))
        && value.parts().is_some_and(|parts| parts.into_iter().all(in_closure))
}

/// The line of a `try` that may fail, if it is the only one that leads to an `except`.
fn single(number: usize, body: &[Line]) -> Option<usize> {
    let at = body.iter().position(|one| matches!(one.step, Step::Try { .. }))?;
    if !body[..at].iter().all(straight) {
        return None;
    }

    let Step::Try { error, failed, .. } = &body[at].step else { return None };
    let [Line { step: Step::Leave { to: Way::Failed(Exit::Try(id)), with }, .. }] =
        failed.as_slice()
    else {
        return None;
    };
    let is_it = *id == number && *with == Some(*error);
    (is_it && body[at + 1..].iter().all(straight)).then_some(at)
}

/// The lines that find out which error came, with those of each way in place of what goes there. `None` where two lead to
/// the same one, whose lines would be there twice.
fn arriving(all: &str, lines: &[Stmt], ways: &[Arm]) -> Option<Vec<Stmt>> {
    let mut lines = lines.to_vec();
    let mut used = vec![0; ways.len()];

    arrive(all, &mut lines, ways, &mut used)?;
    used.iter().all(|count| *count == 1).then_some(lines)
}

/// Puts them into these lines and those below.
fn arrive(all: &str, lines: &mut Vec<Stmt>, ways: &[Arm], used: &mut [usize]) -> Option<()> {
    let [line] = lines.as_mut_slice() else { return None };
    if let StmtKind::Match { arms, .. } = &mut line.kind {
        for arm in arms {
            arrive(all, &mut arm.body, ways, used)?;
            named(arm);
        }
        return Some(());
    }

    let StmtKind::Value(Expr::Leave { value: Some(value), .. }) = &line.kind else { return None };
    let Expr::Call { function, args } = &**value else { return None };
    let [error] = args.as_slice() else { return None };
    if !function.starts_with(&format!("{all}::")) {
        return None;
    }

    let head = format!("{function}(");
    let at = ways.iter().position(|way| way.pattern.starts_with(&head))?;
    let name = ways[at].pattern[head.len()..].strip_suffix(')')?.to_owned();
    used[at] += 1;

    let held = StmtKind::Let { mutable: false, name, ty: None, value: Some(error.clone()) };
    let held = Stmt { kind: held, span: line.span };
    *lines = std::iter::once(held).chain(ways[at].body.iter().cloned()).collect();
    Some(())
}

/// Whether a line only gives something another name.
fn only_named(line: &Stmt) -> bool {
    matches!(line.kind, StmtKind::Let { value: Some(Expr::Name(_)), .. })
}

/// Gives the error in the head of an arm the name that it gets in the first line.
fn named(arm: &mut Arm) {
    let Some(Stmt { kind: StmtKind::Let { name, value: Some(Expr::Name(from)), .. }, .. }) =
        arm.body.first()
    else {
        return;
    };

    let pattern = arm.pattern.strip_suffix(&format!("({from})"));
    if let Some(pattern) = pattern.map(|head| format!("{head}({name})")) {
        arm.pattern = pattern;
        arm.body.remove(0);
    }
}

/// A step with no other route to the handler.
fn straight(line: &Line) -> bool {
    matches!(
        line.step,
        Step::Make { .. }
            | Step::Name { .. }
            | Step::Put { .. }
            | Step::Call { .. }
            | Step::Leave { to: Way::Caller, .. }
    )
}

/// A plain binding that can be moved from the left of the match to its success pattern.
fn success(takes: Option<&str>, ok: &Arm) -> Option<String> {
    match (takes, ok.body.as_slice()) {
        (None, []) => Some("Ok(_)".into()),
        (Some(takes), [Stmt { kind: StmtKind::Last(Expr::Name(value)), .. }])
            if value == "value" =>
        {
            let binding = takes.strip_prefix("let ")?.strip_suffix(" = ")?;
            Some(format!("Ok({binding})"))
        }
        _ => None,
    }
}

/// A call that borrows a cell gives back its loan before the first line of either arm.
fn result(before: &mut Vec<Stmt>, subject: &Expr) -> Expr {
    if let (
        Some(Stmt { kind: StmtKind::Let { name, value: Some(call), .. }, .. }),
        Expr::Name(result),
    ) = (before.last(), subject)
    {
        if name == result && !holds(call) {
            let value = call.clone();
            before.pop();
            return value;
        }
    }
    subject.clone()
}
