//! Blocks, loops, scopes and choices.

use crate::form::inline::holds;
use crate::form::loops::Source;
use crate::form::plain::flow::Frame;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::homes::Opened;
use crate::program::{FileCall, RustName};
use crate::steps::{ends, goes_to, Does, Line, Make, Step, Way};

impl<'a> Plain<'a> {
    /// The lines of a block.
    pub fn lines(&mut self, lines: &'a [Line]) -> Vec<Stmt> {
        self.in_block(lines, true)
    }

    /// The lines of a block or a part of it followed by more statements.
    pub(in crate::form::plain) fn in_block(&mut self, lines: &'a [Line], whole: bool) -> Vec<Stmt> {
        let inherited = self.open.len();
        let mut out = Vec::new();

        for (at, line) in lines.iter().enumerate() {
            if self.sources.left_out.contains(&line.number) {
                continue;
            }
            (self.span, self.number) = (line.span, line.number);
            for slot in self.begins.before(line.number).to_vec() {
                out.push(self.at_hand(self.declared(slot, None)));
            }
            for one in self.opened(|one| one.first == line.number) {
                let kind = self.opens(one.slot, one.changes);
                out.push(self.at_hand(kind));
            }

            match &line.step {
                Step::Together(jobs) => {
                    let group = self.together(jobs, &mut out);
                    out.extend(group);
                    (self.span, self.number) = (line.span, line.number);
                }

                Step::Scope { body, closes, .. } if self.direct_walk(body, closes, &mut out) => {}
                Step::Rust(written) => out.extend(written.iter().map(|one| {
                    let kind = if one.in_text { StmtKind::RustInText } else { StmtKind::Rust };
                    Stmt { kind: kind(one.text.clone()), span: one.span }
                })),
                _ => {
                    out.extend(self.step(line));
                    (self.span, self.number) = (line.span, line.number);
                }
            }

            // The exit drops this block's borrows. Only enclosing names survive in sibling blocks.
            if ends(std::slice::from_ref(line)) {
                self.open.truncate(inherited);
                break;
            }

            let last = whole && self.at_block_end(&lines[at + 1..]);
            self.finish_reads(&mut out, line.number, last);
        }
        out
    }

    /// The exit of the innermost block drops its locals in reverse declaration order.
    fn at_block_end(&self, rest: &[Line]) -> bool {
        let [line] = rest else { return rest.is_empty() };
        let Step::Leave { to: Way::Behind(end), with: None } = line.step else { return false };
        let mut frames = self.frames.iter().rev();
        let frame = frames.find(|frame| !matches!(frame, Frame::Closes([])));
        matches!(frame, Some(Frame::Way(way)) if *way == end)
    }

    /// Ends the borrows of a line before the next one, including a cleanup.
    pub(super) fn finish_reads(&mut self, out: &mut Vec<Stmt>, number: usize, is_end: bool) {
        for one in self.opened(|one| one.last == number).into_iter().rev() {
            let kind = self.closes(one.slot, is_end);
            out.extend(kind.map(|kind| self.at_hand(kind)));
        }
    }

    /// What is open for some lines, of those that `is_it` says yes to.
    fn opened(&self, is_it: impl Fn(&Opened) -> bool) -> Vec<Opened> {
        self.homes
            .opened
            .iter()
            .filter(|one| is_it(one) && self.updates.opens(one.first, one.slot))
            .copied()
            .collect()
    }

    /// The Rust of one step.
    fn step(&mut self, line: &'a Line) -> Vec<Stmt> {
        if self.jobs.cooperative
            && !self.jobs.shielded
            && line.step.waits()
            && matches!(line.step, Step::Call { .. } | Step::Try { .. })
        {
            return self.waiting_call(line);
        }

        let kinds = match &line.step {
            Step::Begin => {
                let out = Expr::name(self.output.as_deref().expect("a generator"));
                let condition = out.method("closing", vec![]);
                let body = self.leave_with(Way::Cancelled, None, None);
                vec![StmtKind::If { condition, body, otherwise: Vec::new() }]
            }

            Step::Suspend(_) => {
                let out = Expr::name(self.output.as_deref().expect("a producer"));
                let value = self.given(line, 0);
                let given = out.method("give", vec![value]).awaited();
                let condition = Expr::Not(Box::new(given));
                let body = self.leave_with(Way::Cancelled, None, None);
                vec![StmtKind::If { condition, body, otherwise: Vec::new() }]
            }

            Step::Leave { to, with } => return self.leave(line, *to, *with),
            Step::Batch { .. } => self.batch(line),
            Step::Loop { way, body } => return self.repeats(line.number, *way, body),
            Step::Scope { way, body, closes } => return self.scope(*way, body, closes),

            Step::Make { into, what: Make::Closure { params, body, .. } } => {
                vec![self.closure(line, *into, params, body)]
            }
            Step::Try { into, does, error, failed, .. } => {
                self.tries(line, *into, does, *error, failed)
            }
            Step::Choose { yes, no, .. } => self.choose(line, yes, no),
            Step::Open { shape, parts, no, .. } => self.open(line, shape, parts, no),

            Step::Catch { number, body, handlers } => self.catch(*number, body, handlers),
            _ => self.single(line),
        };
        (self.span, self.number) = (line.span, line.number);
        kinds.into_iter().map(|kind| self.at_hand(kind)).collect()
    }

    /// One of two ways.
    fn choose(&mut self, line: &Line, yes: &'a [Line], no: &'a [Line]) -> Vec<StmtKind> {
        let condition = self.given(line, 0);
        let (yes, no) = (self.lines(yes), self.lines(no));

        vec![match (yes.is_empty(), no.is_empty()) {
            (true, true) => return Vec::new(),
            (true, false) => {
                let condition = Expr::Not(Box::new(condition));
                StmtKind::If { condition, body: no, otherwise: Vec::new() }
            }
            _ => StmtKind::If { condition, body: yes, otherwise: no },
        }]
    }

    /// Lines that run until something leaves them. Without a way to a second round they are a block.
    fn repeats(&mut self, number: usize, way: usize, body: &'a [Line]) -> Vec<Stmt> {
        let span = self.span;
        let source = self.sources.loops.get(&number).cloned();
        let source = source.map(|(source, gives)| {
            let is_slice = matches!(source, Source::Items(_));
            (self.source(&source, &gives), gives, is_slice)
        });
        let is_once = ends(body) && !goes_to(body, Way::Again(way));

        self.frames.push(Frame::Way(way));
        self.turns += usize::from(!is_once);
        let lines = self.lines(body);
        self.turns -= usize::from(!is_once);
        self.frames.pop();
        let label = self.label(way);

        if let Some((source, gives, is_slice)) = source {
            let names: Vec<&str> = gives.iter().map(|slot| self.names.of(*slot)).collect();
            let pattern = match names.as_slice() {
                [one] => (*one).to_owned(),
                all => format!("({})", all.join(", ")),
            };
            let kind =
                StmtKind::For { label, pattern, source, is_slice, is_iterator: false, body: lines };
            return vec![Stmt { kind, span }];
        }

        let kind = match label {
            Some(label) if is_once => labelled(label, lines),
            None if is_once => return lines,
            label => StmtKind::While { label, condition: None, body: lines },
        };
        vec![Stmt { kind, span }]
    }

    /// Lines that something leaves, with what runs on every way out.
    fn scope(&mut self, way: usize, body: &'a [Line], closes: &'a [Line]) -> Vec<Stmt> {
        let span = self.span;
        let passive = self.passive(closes);
        if !passive {
            if let Some(lines) = self.shared_close(way, body, closes) {
                return lines;
            }
        }

        let before_outer =
            self.frames.iter().any(|f| matches!(f, Frame::Closes(lines) if !lines.is_empty()));
        let explicit = !passive || before_outer;
        self.frames.push(Frame::Way(way));
        if explicit {
            self.frames.push(Frame::Closes(closes));
        }
        let mut lines = self.in_block(body, closes.is_empty());
        if explicit {
            self.frames.pop();
        }
        self.frames.pop();

        // Whoever goes behind the scope passed these lines already.
        if !ends(body) {
            lines.extend(self.normal_close(closes));
        }
        let kind = match self.label(way) {
            Some(label) => labelled(label, lines),
            None if ends(body) || lines.is_empty() => return lines,
            None => StmtKind::Value(block(lines)),
        };
        vec![Stmt { kind, span }]
    }

    /// Whether the closing lines only drop something that runs nothing at its end.
    fn passive(&self, closes: &[Line]) -> bool {
        let Some((last, preparation)) = closes.split_last() else { return true };
        let Step::Call { does: Does::Crate(call), .. } = &last.step else { return false };
        if !matches!(call.name, RustName::OfFile(FileCall::Drop)) {
            return false;
        }
        let Some(held) = last.step.arg(0) else { return false };

        let takes = match preparation {
            [] => true,
            [line] => {
                matches!(line.step, Step::Call { does: Does::HandsOver, into: Some(slot), .. } if slot == held)
            }
            _ => false,
        };
        takes && !self.reach.runs_at_its_end(&self.body.slots[held].ty)
    }

    /// The label of a loop or a scope, if something goes there.
    pub(super) fn label(&self, way: usize) -> Option<String> {
        let label = format!("way{way}");
        self.labels.contains(&label).then_some(label)
    }
}

/// A block that something can leave.
pub fn labelled(label: String, body: Vec<Stmt>) -> StmtKind {
    StmtKind::Value(Expr::Labelled { label, body, end: None })
}

/// Lines in braces, so that what begins in them ends there.
fn block(mut body: Vec<Stmt>) -> Expr {
    match body.pop() {
        // What a value keeps open there would last longer than the lines before it.
        Some(Stmt { kind: StmtKind::Value(value) | StmtKind::Last(value), span })
            if !holds(&value) =>
        {
            Expr::Block { body, value: Box::new(value), at: Some(span) }
        }

        last => {
            body.extend(last);
            Expr::block(body, Expr::Unit)
        }
    }
}
