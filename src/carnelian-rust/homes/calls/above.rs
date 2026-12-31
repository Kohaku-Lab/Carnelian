//! Methods that run where a class above or a trait is called.

use crate::diagnostics::Diagnostic;
use crate::homes::calls::Summary;
use crate::homes::owners::{Owned, Owner};
use crate::homes::{name_of, refused, Summaries};
use crate::program::{Function, Program};
use crate::types::Type;

/// For each method the names of those in whose place it may run.
pub type Above = Vec<(String, Vec<String>)>;

/// The names of the methods in whose place this one may run.
pub fn above(program: &Program, method: &Function, class: Option<&str>) -> Vec<String> {
    let parent = |of: &str| {
        let mut all = program.classes.iter().chain(&program.others);
        all.find(|one| one.name.path == of).and_then(|one| one.parent.clone())
    };
    let classes = std::iter::successors(class.and_then(parent), |of| parent(of));
    let all = classes.chain(method.contract.clone());
    all.map(|of| name_of(&method.name, Some(&of))).collect()
}

/// Whatever a method does may happen where one above it is called.
pub fn stands_in(summaries: &mut Summaries, name: &str, above: &[String]) {
    let Some(own) = summaries.get(name).cloned() else { return };
    for one in above {
        let known = summaries.entry(one.clone()).or_default();
        let own = own.taking(&known.takes);
        known.joins(&own);
    }
}

/// Methods that give or keep more than the one above says, where that is called in another file.
pub fn unknown(program: &Program, summaries: &Summaries, far: &Summaries) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for (method, class) in program.all_functions() {
        let Some(own) = summaries.get(&name_of(&method.name, class)) else { continue };

        let is_more = |name: &String| {
            far.get(name).is_some_and(|known| {
                let mut both = known.clone();
                both.joins(&own.taking(&known.takes));
                both.gives != known.gives || both.keeps != known.keeps
            })
        };
        if above(program, method, class).iter().any(is_more) {
            found.push(refused::unknown(method.span));
        }
    }
    found
}

impl Summary {
    /// The same for a method that takes these, such as an object of the class above.
    fn taking(&self, takes: &[Type]) -> Self {
        if takes.len() != self.takes.len() {
            return self.clone();
        }

        let given = |owner: &Owner, ty: &Type| match owner {
            Owner::Param(at) if self.takes.get(*at) == Some(ty) => takes[*at].clone(),
            _ => ty.clone(),
        };
        let owned = |one: &Owned| one.with_types(&given);

        Self {
            names: self.names.clone(),
            takes: takes.to_vec(),
            gives: owned(&self.gives),
            keeps: self.keeps.iter().map(|(at, one)| (*at, owned(one))).collect(),
            changes: self.changes.clone(),
            moves: self.moves.clone(),
        }
    }
}
