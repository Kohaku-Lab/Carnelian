//! What the lines of a `try` made for its call, and what goes away before an `except` begins.

use crate::form::inline::holds;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::homes::{Held, Home};
use crate::steps::{Kind, Line, Slot};

impl Plain<'_> {
    /// The lines that close what is still open `before` a call where that fails. `None` where something else ends with the
    /// `try` and somebody could notice when.
    pub(super) fn gone(
        &self,
        before: &[Stmt],
        subject: &Expr,
        steps: &[Line],
    ) -> Option<Vec<StmtKind>> {
        let mut open: Vec<&str> = Vec::new();
        for line in before {
            match &line.kind {
                StmtKind::Let { name, .. } if matches!(subject, Expr::Name(one) if one == name) => {
                }
                StmtKind::Let { name, .. } if self.names.is_open(name) => open.push(name),
                StmtKind::Let { name, value, .. } => {
                    let is_silent = self.ends_silently(name, value.as_ref(), steps);
                    is_silent.then_some(())?;
                }

                StmtKind::Collect { name, .. } => {
                    self.ends_silently(name, None, steps).then_some(())?;
                }
                StmtKind::LetSome { .. } | StmtKind::LetList { .. } => return None,
                StmtKind::Value(Expr::Call { function, args }) if function == "drop" => {
                    open.retain(
                        |name| !matches!(args.as_slice(), [Expr::Name(one)] if one == name),
                    );
                }
                _ => {}
            }
        }

        let drops = open.iter().rev().map(|name| Expr::call("drop", Expr::name(name)));
        Some(drops.map(StmtKind::Value).collect())
    }

    /// Whether nobody notices when the thing with a name goes away, or it went to somebody else already.
    fn ends_silently(&self, name: &str, value: Option<&Expr>, steps: &[Line]) -> bool {
        let mut slots = (0..self.body.slots.len()).filter(|slot| self.names.of(*slot) == name);
        slots.next().is_some_and(|slot| {
            let kept = &self.body.slots[slot];
            let is_lent = matches!(self.homes.kinds[slot], Home::View(_) | Home::Change(_));
            if is_lent {
                // What it looks into may be open without a name.
                return !value.is_some_and(holds);
            }

            let is_data = kept.kind == Kind::Value && !self.reach.runs_at_its_end(&kept.ty);
            is_data || self.is_moved(slot, steps)
        })
    }

    /// Whether one of these lines gives a thing away for good.
    fn is_moved(&self, slot: Slot, steps: &[Line]) -> bool {
        let mut held = steps.iter().flat_map(|line| &self.homes.held[line.number]);
        held.any(|(one, how)| *one == slot && matches!(how, Held::Move))
    }
}
