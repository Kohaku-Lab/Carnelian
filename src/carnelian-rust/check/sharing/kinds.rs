//! Which types of objects a function changes, and which objects are of them.

use crate::check::checker::Checker;
use crate::check::sharing::{Nodes, Step};
use crate::program::VarId;
use crate::types::Type;

impl Checker {
    /// Whether one of these objects is a key of a dict or in a set that `var` comes from.
    pub fn is_a_key(&self, var: VarId, changed: &Nodes) -> bool {
        let heap = &self.state.heap;
        let above = self.above(var).into_iter().flat_map(|one| heap.vars[one].iter().cloned());

        let all = heap.reach(&above.collect());
        all.iter().any(|node| {
            let step = match node.ty() {
                Type::Dict(..) => Step::Key,
                Type::Set(_) => Step::Item,
                _ => return false,
            };
            let keys = heap.step(&Nodes::from([node.clone()]), &step);
            !heap.reach(&keys).is_disjoint(changed)
        })
    }

    /// The types of the objects that a function changes in what it is lent, whichever type it belongs to.
    pub fn changed_types(&self, key: &(Option<String>, String)) -> Vec<Type> {
        let all = self.changing.iter().filter(|(one, _)| self.may_run(key, one));
        all.map(|(_, ty)| ty.clone()).collect()
    }

    /// A type for which a method of the trait `of` breaks its word: it changes objects of that type, which
    /// another one may have kept, and the file with the trait does not know that.
    pub fn changes_unknown(&self, key: &(Option<String>, String), of: &str) -> Option<Type> {
        let of_trait = |(class, _): &&(Option<String>, String)| {
            let class = class.as_deref().unwrap_or_default();
            class == of || self.kept.get(class).is_some_and(|kept| kept.contains(of))
        };
        self.storing.iter().find(of_trait)?;

        // Everything that somebody may have given it, and what is in that.
        let methods = self.methods.iter().filter(|((class, _), _)| class == of);
        let params = methods.flat_map(|(_, head)| &head.params);
        let mut open: Vec<Type> = params.map(|param| param.ty.clone()).collect();
        let mut given: Vec<Type> = Vec::new();
        while let Some(ty) = open.pop() {
            if ty.can_change() && !given.contains(&ty) {
                open.extend(self.steps_of(&ty).into_iter().map(|(_, ty)| ty));
                given.push(ty.bare().clone());
            }
        }

        let known = |ty: &Type| {
            let is_far = |class: &String| class.contains("::");
            let mut all = self.changing.iter().filter(|(one, _)| {
                of_trait(&one) && one.1 == key.1 && one.0.as_ref().is_some_and(is_far)
            });
            all.any(|(_, one)| self.is_like(one, ty))
        };
        let own = self.changing.iter().filter(|(one, _)| one == key).map(|(_, ty)| ty);
        let mut own = own.filter(|ty| given.iter().any(|one| self.is_like(ty, one)));
        own.find(|ty| !known(ty)).cloned()
    }

    /// Whether an object of type `given` changes when those of these types do. Of one whose type is open
    /// nobody knows.
    pub fn may_be_changed(&self, types: &[Type], given: &Type) -> bool {
        let is_open = matches!(given, Type::Any(..) | Type::Param(_));
        is_open && !types.is_empty() || types.iter().any(|ty| self.is_like(ty, given))
    }

    /// Whether an object of type `given` is one of those of type `ty`, whatever its open types stand for.
    pub fn is_like(&self, ty: &Type, given: &Type) -> bool {
        match (ty, given) {
            (Type::Param(one), _) => one.traits.iter().all(|of| self.has_trait(given, of)),
            (Type::Any(of, _), _) if self.is_one_of(given, of) => true,
            (Type::Class(one, _), Type::Class(other, _)) => one == other,
            (Type::List(one), Type::List(other)) | (Type::Set(one), Type::Set(other)) => {
                self.is_like(one, other)
            }

            (Type::Dict(_, one), Type::Dict(_, other)) => self.is_like(one, other),
            (Type::Tuple(one), Type::Tuple(other)) => {
                let mut both = one.iter().zip(other);
                one.len() == other.len() && both.all(|(one, other)| self.is_like(one, other))
            }
            _ => ty == given,
        }
    }
}
