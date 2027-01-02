//! The effects of functions, including the calls they make across files and back to themselves.

use std::collections::{BTreeMap, BTreeSet};

use crate::types::Type;

/// What running something may do to objects that others can see.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub looks: Vec<Type>,
    pub changes: Vec<Type>,
    /// Code outside the known calls may touch anything.
    pub unseen: bool,
}

/// Standard functions that touch no object beyond their arguments. They may still stop.
pub(super) const SCALAR_MATH: &[&str] = &[
    "_infinity",
    "_nan",
    "isnan",
    "isinf",
    "isfinite",
    "floor",
    "_floor",
    "ceil",
    "_ceil",
    "trunc",
    "trunc_div",
    "round_to",
    "copysign",
    "clamp",
    "isclose",
    "_made",
    "sqrt",
    "_sqrt",
    "cbrt",
    "pow",
    "exp",
    "_exp",
    "exp2",
    "log",
    "_log",
    "log2",
    "_log2",
    "log10",
    "_log10",
    "log_base",
    "hypot",
    "_hypot",
    "sin",
    "_sin",
    "cos",
    "_cos",
    "tan",
    "_tan",
    "asin",
    "_asin",
    "acos",
    "_acos",
    "atan",
    "atan2",
    "sinh",
    "_sinh",
    "cosh",
    "_cosh",
    "tanh",
    "degrees",
    "radians",
    "gcd",
    "lcm",
    "factorial",
];

impl Effects {
    /// Whether the resolved function needs no other effects added to its direct argument uses.
    pub(crate) fn arguments_only(name: &str) -> bool {
        name.strip_prefix(crate::stdlib::ROOT)
            .and_then(|path| path.strip_prefix("::math::"))
            .is_some_and(|function| SCALAR_MATH.contains(&function))
    }

    /// Add another function's effects and say whether any were new.
    pub fn joins(&mut self, other: &Self) -> bool {
        let mut more = other.unseen && !self.unseen;
        self.unseen |= other.unseen;

        for (here, there) in [(&mut self.looks, &other.looks), (&mut self.changes, &other.changes)]
        {
            for ty in there {
                if !here.contains(ty) {
                    here.push(ty.clone());
                    more = true;
                }
            }
        }

        more
    }
}

/// The effects of each function from what it does itself and the functions it calls.
pub fn settle(all: BTreeMap<String, (Effects, Vec<String>)>) -> BTreeMap<String, Effects> {
    let mut callers = BTreeMap::<&str, Vec<&str>>::new();
    let mut found = BTreeMap::new();
    for (name, (direct, calls)) in &all {
        let mut effects = Effects::default();
        effects.joins(direct);

        for call in calls {
            if !all.contains_key(call) {
                effects.unseen = true;
            } else if name != call {
                callers.entry(call).or_default().push(name);
            }
        }
        found.insert(name.clone(), effects);
    }

    let mut pending: BTreeSet<_> = callers.keys().copied().collect();
    while let Some(name) = pending.pop_first() {
        let effects = found[name].clone();
        for &caller in &callers[name] {
            if found.get_mut(caller).is_some_and(|one| one.joins(&effects))
                && callers.contains_key(caller)
            {
                pending.insert(caller);
            }
        }
    }
    found
}
