//! Steps with lines of their own, and the ways out of them.

use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::lower::stepped::flow::seen::block_of;
use crate::lower::stepped::Stepped;
use crate::lower::types::owned;
use crate::program::Exit;
use crate::steps::{Kind, Line, Slot, Step, Way};

pub use crate::steps::ends;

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
                ty: match &self.body.slots[slot].ty {
                    crate::types::Type::Rust(_) => None,
                    other => Some(owned(other)),
                },
                value: None,
            });
            let mut kinds: Vec<StmtKind> = begins.collect();

            if let Step::Rust(written) = &line.step {
                out.extend(kinds.into_iter().map(|kind| Stmt { kind, span: line.span }));
                out.extend(written.iter().map(|one| {
                    let kind = if one.in_text { StmtKind::RustInText } else { StmtKind::Rust };
                    Stmt { kind: kind(one.text.clone()), span: one.span }
                }));
                break;
            }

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
        // Whoever is lent something to change may move all that is in it, unless a call says less.
        self.low.plan.asks = self.asks("anything", Vec::new());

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
            // Each of its lines has a place of its own, which `lines` keeps.
            Step::Rust(_) => Vec::new(),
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

    /// An unnamed result of the computation can go straight to the caller.
    fn returned(&mut self, slot: Slot) -> Expr {
        let one = &self.body.slots[self.slots.of(slot)];
        if one.name.is_none() && one.kind == Kind::Value && !one.is_part && !one.is_view {
            return Expr::Name(self.name(slot));
        }
        self.kept(slot)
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
                let value = with.map(|slot| self.returned(slot));
                match self.low.raises {
                    Some(_) => StmtKind::Return(Some(self.low.well(value.unwrap_or(Expr::Unit)))),
                    None => StmtKind::Return(value),
                }
            }

            Way::Failed(exit) => {
                let Some(error) = with else {
                    return StmtKind::Value(self.no_rust("an error that is not there"));
                };
                self.fails(error, exit)
            }

            Way::Stop => match with {
                Some(slot) if self.body.slots[slot].kind == Kind::Value => {
                    let args = vec![self.low.plain(&self.local(slot))];
                    let template = format!("{}{{}}", self.low.stop_at(self.span));
                    let condition = Box::new(Expr::Bool(false));
                    StmtKind::Value(Expr::Assert { condition, template, args })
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
