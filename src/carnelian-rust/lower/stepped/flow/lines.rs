//! Steps with lines of their own, and the ways out of them.

use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::stepped::flow::slots::block_of;
use crate::lower::stepped::{no_rust, Stepped};
use crate::lower::types::owned;
use crate::program::Exit;
use crate::steps::{Kind, Line, Slot, Step, Way};

/// Something around a line that a way out of it passes.
#[derive(Clone, Copy, Debug)]
pub enum Frame<'s> {
    /// A loop or a scope with its number.
    Way(usize),
    /// Lines that run on every way out.
    Closes(&'s [Line]),
    /// A `try` with its number.
    Catch(usize),
}

impl<'s> Stepped<'s, '_> {
    /// The lines of a block.
    pub fn lines(&mut self, lines: &'s [Line]) -> Vec<Stmt> {
        let block = block_of(lines);
        let mut out = Vec::new();

        for (at, line) in lines.iter().enumerate() {
            self.span = line.span;
            let begins = self.slots.before(block, at).into_iter().map(|slot| StmtKind::Let {
                mutable: self.slots.changes(slot),
                name: self.name(slot),
                ty: Some(owned(&self.body.slots[slot].ty)),
                value: None,
            });
            let mut kinds: Vec<StmtKind> = begins.collect();

            kinds.extend(self.step(&line.step));
            out.extend(kinds.into_iter().map(|kind| Stmt { kind, span: line.span }));

            // Nothing comes to the lines behind this one.
            if ends(std::slice::from_ref(line)) {
                break;
            }
        }
        out
    }

    /// The Rust of one step.
    fn step(&mut self, step: &'s Step) -> Vec<StmtKind> {
        match step {
            Step::Make { into, what } => vec![self.make(*into, what)],
            Step::Name { into, place } => self.names(*into, place),
            Step::Put { place, from } => vec![self.put(place, *from)],
            Step::Call { into, does, args } => self.call(*into, does, args),
            Step::Try { into, does, args, error, failed } => {
                self.tries(*into, (does, args), *error, failed)
            }

            Step::Choose { on, yes, no } => {
                let on = Expr::Name(self.name(*on));
                let (yes, no) = (self.lines(yes), self.lines(no));

                vec![match yes.is_empty() {
                    true => StmtKind::If {
                        condition: Expr::Not(Box::new(on)),
                        body: no,
                        otherwise: Vec::new(),
                    },
                    false => StmtKind::If { condition: on, body: yes, otherwise: no },
                }]
            }
            Step::Open { on, shape, parts, no } => self.open(*on, shape, parts, no),

            Step::Loop { way, body } => {
                self.frames.push(Frame::Way(*way));
                let body = self.lines(body);
                self.frames.pop();
                let label = self.label(*way);
                vec![StmtKind::While { label, condition: None, body }]
            }
            Step::Scope { way, body, closes } => self.scope(*way, body, closes),
            Step::Catch { number, body, handlers } => self.catch(*number, body, handlers),

            Step::Leave { to, with } => self.leave(*to, *with),
            Step::Rust(lines) => {
                let line = |one: &crate::syntax::tree::RustLine| match one.in_text {
                    true => StmtKind::RustInText(one.text.clone()),
                    false => StmtKind::Rust(one.text.clone()),
                };
                lines.iter().map(line).collect()
            }
        }
    }

    /// The label of a loop or a scope, if something goes there.
    fn label(&self, way: usize) -> Option<String> {
        let label = format!("way{way}");
        self.labels.contains(&label).then_some(label)
    }

    /// Lines that something leaves, with what runs on every way out.
    fn scope(&mut self, way: usize, body: &'s [Line], closes: &'s [Line]) -> Vec<StmtKind> {
        self.frames.push(Frame::Way(way));
        self.frames.extend((!closes.is_empty()).then_some(Frame::Closes(closes)));
        let mut lines = self.lines(body);
        if !closes.is_empty() {
            self.frames.pop();
            if !ends(body) {
                lines.extend(self.lines(closes));
            }
        }
        self.frames.pop();

        match self.label(way) {
            Some(label) => {
                vec![StmtKind::Value(Expr::Labelled { label, body: lines, end: None })]
            }
            None => lines.into_iter().map(|line| line.kind).collect(),
        }
    }

    /// Goes on somewhere else, past everything that runs on the way.
    fn leave(&mut self, to: Way, with: Option<Slot>) -> Vec<StmtKind> {
        let from = way_out(&self.frames, to);
        let mut lines = Vec::new();

        if !matches!(to, Way::Stop | Way::Never) {
            let around = self.frames.clone();
            for at in (from..around.len()).rev() {
                if let Frame::Closes(closes) = around[at] {
                    self.frames.truncate(at);
                    lines.extend(self.lines(closes).into_iter().map(|line| line.kind));
                }
            }
            self.frames = around;
        }

        lines.push(self.goes(to, with));
        lines
    }

    /// The line that goes there.
    fn goes(&mut self, to: Way, with: Option<Slot>) -> StmtKind {
        match to {
            Way::Behind(way) => {
                let label = format!("way{way}");
                self.labels.insert(label.clone());
                StmtKind::Value(Expr::Leave { label, value: None })
            }

            Way::Again(way) => {
                let label = format!("way{way}");
                self.labels.insert(label.clone());
                StmtKind::ContinueAt(label)
            }

            Way::Caller => {
                let value = with.map(|with| self.kept(with));
                match self.low.raises {
                    Some(_) => StmtKind::Return(Some(self.low.well(value.unwrap_or(Expr::Unit)))),
                    None => StmtKind::Return(value),
                }
            }

            Way::Failed(exit) => {
                let Some(error) = with else {
                    return StmtKind::Value(no_rust("an error that is not there"));
                };
                self.fails(error, exit)
            }

            Way::Stop => match with {
                Some(slot) if self.body.slots[slot].kind == Kind::Value => {
                    let (value, line) = (self.local(slot), self.low.line(self.span));
                    let said = self.low.read(&value);
                    let template = "{}, line {}".to_owned();
                    StmtKind::Value(Expr::Call {
                        function: "panic!".to_owned(),
                        args: vec![Expr::Text(template), said, line],
                    })
                }

                _ => {
                    let line = self.low.line(self.span);
                    StmtKind::Value(self.low.help(Helper::Nothing, vec![line]))
                }
            },

            Way::Never => StmtKind::Value(Expr::name("unreachable!()")),
        }
    }
}

/// The first of the frames that a way out passes. Those before it stay around.
pub fn way_out(frames: &[Frame<'_>], to: Way) -> usize {
    let is_target = |frame: &Frame<'_>| match (to, frame) {
        (Way::Behind(way) | Way::Again(way), Frame::Way(one)) => way == *one,
        (Way::Failed(Exit::Try(number)), Frame::Catch(one)) => number == *one,
        _ => false,
    };
    frames.iter().rposition(is_target).map_or(0, |at| at + 1)
}

/// Whether nothing comes to the end of these lines.
pub fn ends(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Leave { .. } | Step::Rust(_) => true,
        Step::Choose { yes, no, .. } => ends(yes) && ends(no),
        Step::Loop { way, body } => !goes_behind(body, *way),

        Step::Scope { way, body, closes } => ends(closes) || ends(body) && !goes_behind(body, *way),
        Step::Catch { body, handlers, .. } => {
            ends(body) && handlers.iter().all(|one| ends(&one.body))
        }
        _ => false,
    })
}

/// Whether something in these lines goes behind the loop or scope with this number.
fn goes_behind(lines: &[Line], way: usize) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Leave { to: Way::Behind(to), .. } => *to == way,
        step => super::slots::below(step).into_iter().any(|(lines, _)| goes_behind(lines, way)),
    })
}
