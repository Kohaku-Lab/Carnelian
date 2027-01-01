//! What is still needed after a line.

use crate::check::checker::Checker;
use crate::check::flow::Binding;

impl Checker {
    /// Whether the program says a name from the place `from` on. In a loop, what stands before is
    /// said again, unless the name gets its meaning anew there.
    pub fn is_used(&self, binding: &Binding, from: usize) -> bool {
        let comes_again = |at: usize| {
            let mut loops = self.loops.iter().map(|one| one.span);
            loops.any(|span| binding.site < span.start && (span.start..span.end).contains(&at))
        };

        let mut said = self.mentions.iter().filter(|mention| mention.name == binding.name);
        said.any(|mention| {
            let possible =
                mention.at >= from && !self.other_arms.iter().any(|arm| arm.contains(&mention.at));
            possible || comes_again(mention.at)
        })
    }

    /// Whether a name was local to the preceding `with` block.
    pub fn is_done_with(&self, before: &Binding) -> bool {
        let is_in_loop = self.loops.iter().any(|around| around.span.start > before.site);
        let is_right_there = before.depth + 1 == self.depth && !is_in_loop;
        is_right_there && self.is_only_held(&before.name, before.site, None)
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
}
