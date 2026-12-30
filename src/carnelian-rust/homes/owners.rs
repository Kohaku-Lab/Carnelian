//! Whose a value may be.

use std::collections::BTreeSet;

use crate::steps::Slot;

/// Somebody who has an object besides the function at hand.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    /// The caller, who gave it for this parameter.
    Param(Slot),
    /// The whole file, under this name.
    File(String),
}

/// Who else may have a value, and who else may have something in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owned {
    pub itself: BTreeSet<Owner>,
    pub inside: BTreeSet<Owner>,
    /// Whose the last item of a list may be, as long as nothing came behind it.
    pub last: Option<Box<Owned>>,
}

impl Owned {
    /// A value that somebody has, with everything in it.
    pub fn by(owner: Owner) -> Self {
        let all = BTreeSet::from([owner]);
        Self { itself: all.clone(), inside: all, last: None }
    }

    /// Everybody who may have something of it.
    pub fn all(&self) -> BTreeSet<Owner> {
        self.itself.union(&self.inside).cloned().collect()
    }

    /// Something new that holds this one.
    pub fn held(&self) -> Self {
        Self { inside: self.all(), ..Self::default() }
    }

    /// What is one step inside of it.
    pub fn part(&self) -> Self {
        Self { itself: self.all(), inside: self.all(), last: None }
    }

    /// Only the owners that may have it, by `itself`, and those that may have something in it, by `inside`.
    pub fn only(
        mut self,
        itself: impl Fn(&Owner) -> bool,
        inside: impl Fn(&Owner) -> bool,
    ) -> Self {
        self.itself.retain(itself);
        self.inside.retain(inside);
        self
    }

    /// Either this or the other.
    pub fn joins(&mut self, other: &Owned) {
        self.itself.extend(other.itself.iter().cloned());
        self.inside.extend(other.inside.iter().cloned());
        if self.last != other.last {
            self.last = None;
        }
    }

    /// This, and the other is in it now.
    pub fn takes_in(&mut self, other: &Owned) {
        self.inside.extend(other.all());
    }
}
