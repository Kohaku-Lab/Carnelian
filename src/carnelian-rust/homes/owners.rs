//! Whose a value may be.

use std::collections::BTreeMap;

use crate::check::{moved, moved_type};
use crate::homes::reach::Reach;
use crate::steps::Slot;
use crate::types::Type;

/// Somebody who has an object besides the function at hand.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    /// The caller, who gave it for this parameter.
    Param(Slot),
    /// The whole file, under this name.
    File(String),
    /// Whoever has what this function gave as a `view`.
    View(String),
}

/// Objects that others have: for each owner the types of those, by how a program writes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shares(BTreeMap<(Owner, String), Type>);

impl Shares {
    /// One object of a type.
    fn one(owner: &Owner, ty: &Type) -> Self {
        let ty = ty.bare().clone();
        Self(BTreeMap::from([((owner.clone(), ty.to_string()), ty)]))
    }

    /// Each owner with a type of what it has.
    pub fn iter(&self) -> impl Iterator<Item = (&Owner, &Type)> {
        self.0.iter().map(|((owner, _), ty)| (owner, ty))
    }

    /// These and those.
    pub fn joins(&mut self, other: &Shares) {
        self.0.extend(other.0.iter().map(|(key, ty)| (key.clone(), ty.clone())));
    }

    /// The same, as a file sees it from which `path` leads to this one.
    fn seen_by(&self, path: &str) -> Self {
        let mut seen = Self::default();
        for (owner, ty) in self.iter() {
            let owner = match owner {
                Owner::File(name) => Owner::File(moved(path, name)),
                owner => owner.clone(),
            };
            seen.joins(&Self::one(&owner, &moved_type(path, ty)));
        }
        seen
    }

    /// The same with other types.
    fn with_types(&self, given: &impl Fn(&Owner, &Type) -> Type) -> Self {
        let mut all = Self::default();
        self.iter().for_each(|(owner, ty)| all.joins(&Self::one(owner, &given(owner, ty))));
        all
    }

    /// Only those that `keeps` says yes to.
    fn only(mut self, keeps: impl Fn(&Type) -> bool) -> Self {
        self.0.retain(|_, ty| keeps(ty));
        self
    }
}

/// Who else may have a value, and what in it somebody else may have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owned {
    pub itself: Shares,
    pub inside: Shares,
    /// Whose the last item of a list may be, as long as nothing came behind it.
    pub last: Option<Box<Owned>>,
    /// Whether the name has handed over its value on any path here.
    pub gone: bool,
    /// A borrowing result created here has not been consumed on every path.
    pub outstanding: bool,
    /// Local foreign values that this name may still reach.
    pub endpoints: Vec<Slot>,
}

impl Owned {
    /// A value of a type that somebody has, with everything in it.
    pub fn by(owner: &Owner, ty: &Type, reach: &Reach) -> Self {
        let mut inside = Shares::default();
        reach.inside(ty.bare()).iter().for_each(|one| inside.joins(&Shares::one(owner, one)));
        Self { itself: Shares::one(owner, ty), inside, ..Self::default() }
    }

    /// The same, as a file sees it from which `path` leads to this one.
    pub fn seen_by(&self, path: &str) -> Self {
        let (itself, inside) = (self.itself.seen_by(path), self.inside.seen_by(path));
        Self { itself, inside, endpoints: self.endpoints.clone(), ..Self::default() }
    }

    /// The same with other types.
    pub fn with_types(&self, given: &impl Fn(&Owner, &Type) -> Type) -> Self {
        let (itself, inside) = (self.itself.with_types(given), self.inside.with_types(given));
        Self { itself, inside, endpoints: self.endpoints.clone(), ..Self::default() }
    }

    /// Whether nobody else has any of it.
    pub fn is_nobodys(&self) -> bool {
        self.itself.0.is_empty() && self.inside.0.is_empty()
    }

    /// Everything that somebody may have of it.
    pub fn all(&self) -> Shares {
        let mut all = self.itself.clone();
        all.joins(&self.inside);
        all
    }

    /// Something new that holds this one.
    pub fn held(&self) -> Self {
        Self { inside: self.all(), endpoints: self.endpoints.clone(), ..Self::default() }
    }

    /// Something new with the same in it, such as a sorted list.
    pub fn fresh(&self) -> Self {
        Self { inside: self.inside.clone(), endpoints: self.endpoints.clone(), ..Self::default() }
    }

    /// The same without what these own.
    pub fn without(mut self, is_out: impl Fn(&Owner) -> bool) -> Self {
        for shares in [&mut self.itself, &mut self.inside] {
            shares.0.retain(|(owner, _), _| !is_out(owner));
        }
        self
    }

    /// What is one step inside of it.
    pub fn part(&self) -> Self {
        Self { itself: self.inside.clone(), ..self.fresh() }
    }

    /// The same where the object may be of a class below its own, which has fields that nobody sees here.
    pub fn part_of_any(&self, reach: &Reach) -> Self {
        let mut part = self.part();
        part.itself.joins(&self.itself.clone().only(|ty| reach.hides(ty)));
        part
    }

    /// The same for a value of the type `ty`: only what that type can be, and can hold.
    pub fn of_type(self, ty: &Type, reach: &Reach) -> Self {
        let mut itself = Shares::default();
        for (owner, _) in self.itself.only(|from| reach.holds(from, ty)).iter() {
            itself.joins(&Shares::one(owner, ty));
        }
        Self {
            itself,
            inside: self.inside.only(|from| reach.meets_inside(from, ty)),
            last: self.last,
            endpoints: self.endpoints,
            gone: false,
            outstanding: false,
        }
    }

    /// Either this or the other.
    pub fn joins(&mut self, other: &Owned) {
        self.gone |= other.gone;
        self.outstanding |= other.outstanding;
        self.also(other);
        self.itself.joins(&other.itself);
        self.inside.joins(&other.inside);
        if self.last != other.last {
            self.last = None;
        }
    }

    /// This, and the other is in it now.
    pub fn takes_in(&mut self, other: &Owned) {
        self.inside.joins(&other.all());
        self.also(other);
    }

    /// Records all possible sources, independent of which branch supplied them.
    pub fn also(&mut self, other: &Owned) {
        for &slot in &other.endpoints {
            if !self.endpoints.contains(&slot) {
                self.endpoints.push(slot);
            }
        }
    }
}
