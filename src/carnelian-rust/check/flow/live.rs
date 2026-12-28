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

    /// Whether the body of a loop looks at one of its items, now or when it comes again.
    pub fn is_used_in(&self, around: &Loop, item: VarId) -> bool {
        let (name, span) = (&self.vars[item].name, around.span);
        let mut said = self.mentions.iter().filter(|mention| mention.name == *name);
        said.any(|mention| (span.start..span.end).contains(&mention.at))
    }
}
