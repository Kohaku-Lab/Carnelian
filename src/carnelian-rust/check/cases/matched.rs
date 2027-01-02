//! A `match` with its cases.

use crate::check::cases::coverage::{is_reached, left_out, Variants};
use crate::check::cases::parts::Found;
use crate::check::checker::{Checker, Head};
use crate::check::flow::{given_everywhere, State};
use crate::check::values::given_in;
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::program::{Arm, Case, Expr, ExprKind, Role, Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `match subject:`, which stands at `span`. A name that gets a value in all cases has one after it.
    pub fn matched(
        &mut self,
        subject: &tree::Expr,
        arms: &[tree::Arm],
        taker: Option<&tree::StmtKind>,
        span: Span,
    ) -> Vec<StmtKind> {
        let bodies: Vec<&[tree::Stmt]> = arms.iter().map(|arm| arm.body.as_slice()).collect();

        let bound = || {
            let names = arms.iter().flat_map(|arm| names_of(&arm.case));
            let names = names.map(|name| name.text.clone());
            names.chain(bodies.iter().flat_map(|body| given_in(body))).collect()
        };
        let given = given_everywhere(&bodies, &|one| self.exits_behind(one, bound));
        let mut lines = self.declare_all(given, None);

        let asked = subject;
        let subject = self.value(subject).whole_union();
        let subject = self.match_subject(subject, arms);
        let subject = self.held(subject, arms, &mut lines);

        if subject.ty == Type::None {
            self.wrong(
                Kind::Type,
                subject.span,
                "this gives nothing, and there is no case for that",
            );
        }

        // Each case begins where the value is known, and all meet behind the last.
        let start = self.state.clone();
        let (mut is_right, mut gives) = (true, arms.is_empty());
        let (mut made, mut ends): (Vec<Arm>, Vec<Option<State>>) = (Vec::new(), Vec::new());

        for arm in arms {
            let (made_arm, end, is_wrong) = self.arm(arm, asked, &subject, &made, &start, span);
            gives |= arm.gives && !matches!(made_arm.body.last(), Some(line) if line.exits());
            if is_wrong {
                is_right = false;
            } else {
                self.can_be_reached(&made_arm.case, &made, &subject.ty, arm.case.span);
                made.push(made_arm);
            }

            ends.push(end);
        }
        self.meet(ends);

        if let Some(taker) = taker.filter(|_| !gives) {
            self.takes_nothing(taker, asked);
        }
        if is_right {
            self.is_complete(&subject, &made, asked.span, self.case_below(arms));
        }
        lines.push(StmtKind::Match { subject, arms: made });
        lines
    }

    /// The value that is compared, with a variable of its own when a case has a name for all of it.
    fn held(&mut self, value: Expr, arms: &[tree::Arm], lines: &mut Vec<StmtKind>) -> Expr {
        if let ExprKind::Tuple(parts) = value.kind {
            let is_open = |part: &Expr| part.ty.can_change() && !part.is_steady();
            let is_needed = parts.iter().any(is_open);
            let parts = parts.into_iter().map(|part| match is_needed && !part.is_steady() {
                true => self.waits(part, lines),
                false => part,
            });
            return Expr { kind: ExprKind::Tuple(parts.collect()), ..value };
        }

        let mut is_past_none = false;
        let mut is_needed = false;
        for arm in arms {
            is_needed |= match &arm.case.kind {
                tree::CaseKind::Name(_) => !is_past_none,
                kind => matches!(kind, tree::CaseKind::As(..)),
            };
            is_past_none |= arm.guard.is_none() && is_written_none(&arm.case);
        }

        if !is_needed || value.is_steady() || value.ty == Type::Broken || value.ty == Type::None {
            return value;
        }
        // Keep the original precision available to the pattern even when `as` needs a temporary.
        if let ExprKind::Widened(inner) = value.kind {
            return crate::check::values::widened(self.waits(*inner, lines));
        }
        self.waits(value, lines)
    }

    /// The value in a variable of its own.
    fn waits(&mut self, value: Expr, lines: &mut Vec<StmtKind>) -> Expr {
        let span = value.span;
        let var = self.variable("value", value.ty.clone(), Role::Waiting, span);
        self.holds_on(var, &value);
        lines.push(StmtKind::Set { var, value, is_first: true });
        self.local(var, span)
    }

    /// One case, which comes after those `before` it, what is known at its end, and whether it is wrong.
    fn arm(
        &mut self,
        arm: &tree::Arm,
        asked: &tree::Expr,
        subject: &Expr,
        before: &[Arm],
        start: &State,
        span: Span,
    ) -> (Arm, Option<State>, bool) {
        let (mut made, mut is_wrong) = ((Case::Invalid, None), false);
        let is_past_none = covers_none(before);

        let (body, end) = self.way(start, |checker| {
            checker.line = arm.case.span.start;
            let mut found = Found::new(subject);
            found.is_past_none = is_past_none;
            let count = checker.found.len();
            let case = checker.case(&arm.case, &subject.ty, &mut found);
            is_wrong = checker.found.len() > count;
            let vars = case.vars();
            checker.narrow_case(subject, &case);

            if is_past_none || says_a_value(&case) {
                checker.has_value(asked);
            }

            let guard = arm.guard.as_ref().map(|guard| checker.guard(guard));
            made = (case, guard);
            let mut lines = checker.own_items(&vars);
            lines.extend(checker.lines_of_case(arm));
            checker.stays_apart(&vars, &lines);
            lines
        });

        let names = names_of(&arm.case);
        for name in names {
            self.stays_hidden(name, (span, name.span.end), "case other:");
        }
        let (case, guard) = made;
        (Arm { case, guard, body }, end, is_wrong)
    }

    /// What has to hold besides a case. It is worked out for cases that are not taken too.
    fn guard(&mut self, guard: &tree::Expr) -> Expr {
        let made = self.condition(guard);
        if !made.changed_places().is_empty() {
            let message = "a case only looks at things, and this changes something".to_owned();
            self.wrong_type(made.span, message, "do it before", "found = ...".to_owned());
        }

        self.assume(guard, true);
        made
    }

    /// Checks that lines look at nothing that the names of their case are parts of, when they change
    /// one of these.
    fn stays_apart(&mut self, vars: &[usize], lines: &[Stmt]) {
        self.source_stays(vars, lines, "the case");
    }

    /// Checks that no case before this one takes everything that it is for.
    fn can_be_reached(&mut self, case: &Case, before: &[Arm], ty: &Type, span: Span) {
        let taken = before.iter().filter(|arm| arm.guard.is_none()).map(|arm| &arm.case);
        let variants = self.what_variants_hold();
        if *ty != Type::Broken && !is_reached(taken.collect(), case, ty, &variants) {
            self.wrong(Kind::Type, span, "the cases above take everything that this one is for");
        }
    }

    /// The types of the parts of every variant.
    fn what_variants_hold(&self) -> Variants<'_> {
        let types = |head: &Head| {
            let mut fields = &head.params;
            if head.gives.union().is_some() {
                if let Type::Class(class, _) = &fields[0].ty {
                    fields = &self.heads[&class.path].params;
                }
            }
            fields.iter().map(|part| part.ty.clone()).collect()
        };

        let all = self.variants.iter().map(|(of, heads)| {
            let mut parts: Vec<_> =
                heads.iter().map(|(name, head)| (name.clone(), types(head))).collect();
            if self.needs_fallback(of) {
                parts.push((String::new(), vec![]));
            }
            (of.clone(), parts)
        });
        Variants { enums: all.collect(), checker: self }
    }

    /// Checks that there is a case for every value.
    fn is_complete(&mut self, subject: &Expr, arms: &[Arm], span: Span, edit: Option<Edit>) {
        let taken = arms.iter().filter(|arm| arm.guard.is_none()).map(|arm| &arm.case);
        if subject.ty == Type::Broken || subject.ty == Type::None {
            return;
        }
        let variants = self.what_variants_hold();
        let Some(left) = left_out(taken.collect(), &subject.ty, &variants) else {
            return;
        };

        let message = match left.as_str() {
            "_" => "there is no case for any other value".to_owned(),
            left => format!("there is no case for `{left}`"),
        };
        let mut wrong = Diagnostic::new(Kind::Type, span, message);
        if left != "_" {
            wrong = wrong.or("say what happens then", format!("case {left}:"));
        }
        self.found.push(wrong.or("say what happens in every other case", "case _:").edit(edit));
    }

    /// A case below the others in which nothing happens, as in Python without one.
    fn case_below(&self, arms: &[tree::Arm]) -> Option<Edit> {
        let last = arms.last()?;
        let text = &self.own_source.text;
        let before = text.get(..last.case.span.start)?;
        let line = &before[before.rfind('\n').map_or(0, |at| at + 1)..];
        let space = &line[..line.len() - line.trim_start().len()];

        let end = text.get(..end_of(last.body.last()?))?.trim_end().len();
        let end = end + text.get(end..)?.find(['\r', '\n']).unwrap_or(text.len() - end);
        let case = format!("\n{space}case _:\n{space}    pass");
        Some(Edit { changes: vec![(Span::new(end, end), case)], keeps: true })
    }
}

/// The end of a line with all that is below it.
fn end_of(line: &tree::Stmt) -> usize {
    let inner = match &line.kind {
        tree::StmtKind::Function(one) => vec![one.body.as_slice()],
        _ => line.blocks(),
    };
    let ends = inner.into_iter().filter_map(|block| block.last()).map(end_of);
    ends.max().unwrap_or(0).max(line.span.end)
}

/// Whether a case is `None`, as it is written.
fn is_written_none(case: &tree::Case) -> bool {
    matches!(&case.kind, tree::CaseKind::Value(one) if matches!(one.kind, tree::ExprKind::None))
}

/// Whether one of these cases takes `None`, so that it is not there for the next one.
fn covers_none(arms: &[Arm]) -> bool {
    let free = arms.iter().filter(|arm| arm.guard.is_none());
    free.map(|arm| &arm.case).any(is_none)
}

/// Whether a case takes `None`.
fn is_none(case: &Case) -> bool {
    match case {
        Case::Nothing => true,
        Case::Either(all) => all.iter().any(is_none),
        Case::As(inner, _) => is_none(inner),
        _ => false,
    }
}

/// Whether a case takes no `None`.
fn says_a_value(case: &Case) -> bool {
    match case {
        Case::Some(_) => true,
        Case::Either(all) => all.iter().all(says_a_value),
        Case::As(inner, _) => says_a_value(inner),
        _ => false,
    }
}

/// Every name that a case gives.
fn names_of(case: &tree::Case) -> Vec<&tree::Name> {
    let own = match &case.kind {
        tree::CaseKind::Name(name) | tree::CaseKind::As(_, name) => Some(name),
        tree::CaseKind::Rest(name) => name.as_ref(),
        _ => None,
    };
    own.into_iter().chain(case.children().into_iter().flat_map(names_of)).collect()
}
