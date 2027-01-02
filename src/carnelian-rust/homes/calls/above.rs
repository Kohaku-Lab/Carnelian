//! Methods that run where a class above or a trait is called.

use crate::homes::calls::Summary;
use crate::homes::lent::Lends;
use crate::homes::owners::{Owned, Owner};
use crate::homes::{name_of, Summaries};
use crate::program::{Function, More, Program};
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
    above.iter().for_each(|one| stands_for(summaries, one, &own));
}

/// Adds what one method does to what is known of another one, in whose place it may run.
pub fn stands_for(summaries: &mut Summaries, name: &str, own: &Summary) {
    let known = summaries.entry(name.to_owned()).or_default();
    let own = own.taking(&known.takes);
    known.joins(&own);
}

/// The methods that give more of what they get than one above them, by what each function does by itself.
pub fn giving_more(own: &Summaries, above: &Above) -> Above {
    let gives_more = |name: &str, of: &String| {
        let (Some(one), Some(known)) = (own.get(name), own.get(of)) else { return false };
        let mut both = known.gives.clone();
        both.joins(&one.taking(&known.takes).gives);
        both != known.gives
    };
    let more = above.iter().filter(|(name, all)| all.iter().any(|of| gives_more(name, of)));
    more.cloned().collect()
}

/// Methods that give, keep or move more than the one above says, where that is called in another file.
pub fn unknown(
    program: &Program,
    (summaries, far): (&Summaries, &Summaries),
    lends: &Lends,
) -> Vec<More> {
    let mut found = Vec::new();
    for (method, class) in program.all_functions() {
        let name = name_of(&method.name, class);
        let Some(own) = summaries.get(&name) else { continue };

        let mut more = More { name: name.clone(), gives: false, span: method.span };
        let mut is_more = false;
        for one in above(program, method, class) {
            let Some(known) = far.get(&one) else { continue };
            let mut both = known.clone();
            both.joins(&own.taking(&known.takes));
            more.gives |= both.gives != known.gives;
            is_more |= both.keeps != known.keeps
                || both.moves != known.moves
                || both.retained != known.retained;

            let stay = |name: &str| lends.get(name).cloned().unwrap_or_default();
            is_more |= !stay(&one).is_subset(&stay(&name));
        }
        if is_more || more.gives {
            found.push(more);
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
            identities: self.identities.clone(),
            retained: self.retained.clone(),
            gives: owned(&self.gives),
            keeps: self.keeps.iter().map(|(at, one)| (*at, owned(one))).collect(),
            changes: self.changes.clone(),
            moves: self.moves.clone(),
        }
    }
}
