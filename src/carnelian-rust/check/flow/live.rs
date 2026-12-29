//! What is still needed after a line.

use crate::check::checker::Checker;
use crate::check::flow::{Binding, Loop};
use crate::program::VarId;

impl Checker {
    /// Whether the program may look at a variable on this line or later.
    pub fn is_live(&self, var: VarId) -> bool {
        let known = self.around.iter().chain([&self.names]).flat_map(|names| names.values());
        let mut known = known.filter(|binding| binding.place.root() == Some(var));

        known.any(|binding| self.is_used(binding, self.line))
    }

    /// Whether the program says a name from the place `from` on. In a loop, what stands before is
    /// said again, unless the name gets its meaning anew there.
    pub fn is_used(&self, binding: &Binding, from: usize) -> bool {
        let comes_again = |at: usize| {
            let mut loops = self.loops.iter().map(|one| one.span);
            loops.any(|span| binding.site < span.start && (span.start..span.end).contains(&at))
        };

        let mut said = self.mentions.iter().filter(|mention| mention.name == binding.name);
        said.any(|mention| mention.at >= from || comes_again(mention.at))
    }

    /// Whether a name that stands at `site` only means what a `with` holds until its lines are over. What the
    /// program says with this name later is about something else. `end` may be the end of a block around.
    pub fn is_only_held(&self, name: &str, site: usize, end: Option<usize>) -> bool {
        let given = || self.entered.iter().filter(|one| one.name == name);
        let Some(own) = given().find(|one| one.at == site) else {
            return false;
        };
        let is_new = |from: usize, at: usize| given().any(|one| (from..at).contains(&one.at));
        let said = || self.mentions.iter().filter(|one| one.name == name).map(|one| one.at);

        // A loop begins again before the `with`.
        let comes_again = self.loops.iter().any(|around| {
            let start = around.span.start;
            said().any(|at| (start..site).contains(&at) && !is_new(start, at))
        });
        let end = end.unwrap_or(own.end);
        let next = said().filter(|at| *at >= end).min();
        !comes_again && next.is_none_or(|next| is_new(end, next))
    }

    /// Whether the body of a loop looks at one of its items, now or when it comes again.
    pub fn is_used_in(&self, around: &Loop, item: VarId) -> bool {
        let (name, span) = (&self.vars[item].name, around.span);
        let mut said = self.mentions.iter().filter(|mention| mention.name == *name);
        said.any(|mention| (span.start..span.end).contains(&mention.at))
    }
}
