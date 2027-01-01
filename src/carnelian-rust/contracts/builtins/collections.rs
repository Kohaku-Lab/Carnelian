//! What the methods of lists, dicts and sets do.

use crate::contracts::builtins::absent::{not_of_dicts, not_of_lists, not_of_sets};
use crate::contracts::contract::{Contract, Gives, Moves, Runs, Use};
use crate::types::builtins::Method;

/// The first argument changes, and the others stay in it.
const PUT: &[Use] = &[Use::Change, Use::Keep];

/// Finding a key may run the methods of the program for it.
const FINDS: &[Runs] = &[Runs::Hashes, Runs::Equals];

/// What `extend` does with things that stand right in a list: they go over to this one.
pub fn moves_in() -> Contract {
    Contract::change("{0}.extend({1})", Moves::Nothing).uses(&[Use::Change, Use::Take])
}

/// A method of a list.
pub fn of_list(method: Method) -> Option<Contract> {
    Some(match method {
        Method::Append => Contract::change("{0}.push({1})", Moves::Nothing).uses(PUT),
        Method::Extend => Contract::change("{0}.extend_from_slice({1})", Moves::Nothing).shares(),
        Method::Insert => Contract::change("crn::insert({0}, {1}, {2})", Moves::Behind(1)).uses(&[
            Use::Change,
            Use::Look,
            Use::Keep,
        ]),
        Method::Pop => Contract::change("crn::pop({0}, {1|-1}, {line})", Moves::Behind(1))
            .gives(Gives::Pointer),

        Method::Remove => Contract::change("crn::list_remove({0}, {&1}, {line})", Moves::All)
            .runs(&[Runs::Equals]),
        Method::Clear => Contract::change("{0}.clear()", Moves::All),
        Method::Sort => {
            Contract::change("{0}.sort_by({order})", Moves::All).runs(&[Runs::Orders, Runs::Calls])
        }
        Method::Reverse => Contract::change("{0}.reverse()", Moves::All),

        Method::Copy => Contract::of("{0}.to_vec()").gives(Gives::Shared),
        Method::Count => Contract::of("crn::list_count({0}, {&1})").runs(&[Runs::Equals]),
        Method::Index => Contract::of("crn::list_index({0}, {&1}, {2|0}, {3|i64::MAX}, {line})")
            .runs(&[Runs::Equals]),
        not_of_lists!() => return None,
    })
}

/// A method of a dict.
pub fn of_dict(method: Method, count: usize) -> Option<Contract> {
    Some(match method {
        // What stands behind the key, or the last argument, which is worked out in any case.
        Method::Get if count == 1 => {
            Contract::of("{0}.get({&1}).cloned()").gives(Gives::Pointer).runs(FINDS)
        }

        Method::Get => Contract::of("{0}.get({&1}).cloned().unwrap_or({2})")
            .uses(&[Use::Look, Use::Look, Use::Keep])
            .gives(Gives::Pointer)
            .runs(FINDS),
        Method::SetDefault => {
            Contract::change("crn::setdefault({0}, {&1}, {2|None})", Moves::Nothing)
                .uses(PUT)
                .gives(Gives::Pointer)
                .runs(FINDS)
        }

        Method::Pop | Method::PopOptional => removed(method, count),
        Method::PopItem => {
            Contract::change("crn::popitem({0}, {line})", Moves::Last).gives(Gives::Pointer)
        }

        Method::Update => {
            Contract::change("crn::dict_update({0}, {1})", Moves::All).shares().runs(FINDS)
        }
        Method::Clear => Contract::change("{0}.clear()", Moves::All),
        Method::Copy => Contract::of("{0}.clone()").gives(Gives::Shared),

        Method::Keys => {
            Contract::of("{0}.keys().cloned().collect::<Vec<_>>()").gives(Gives::Shared)
        }
        Method::Values => {
            Contract::of("{0}.values().cloned().collect::<Vec<_>>()").gives(Gives::Shared)
        }

        Method::Items => Contract::of(
            "{0}.iter().map(|(key, value)| (key.clone(), value.clone())).collect::<Vec<_>>()",
        )
        .gives(Gives::Shared),
        not_of_dicts!() => return None,
    })
}

/// `get` where some keys have `None`, which is the same as a missing key unless there is a default.
pub fn get_maybe(count: usize) -> Option<Contract> {
    let one = of_dict(Method::Get, count)?;
    Some(if count == 1 {
        Contract { rust: "{0}.get({&1}).cloned().flatten()", ..one }
    } else {
        one
    })
}

/// Removing a key either returns the optional value, stops or uses an evaluated default.
fn removed(method: Method, count: usize) -> Contract {
    let take = |text| Contract::change(text, Moves::Key(1)).gives(Gives::Pointer).runs(FINDS);
    match (method, count) {
        (Method::PopOptional, _) => take("{0}.remove({&1})"),
        (_, 1) => take("crn::remove({0}, {&1}, {line})"),
        _ => take("{0}.remove({&1}).unwrap_or({2})").uses(&[Use::Change, Use::Look, Use::Keep]),
    }
}

/// A method of a set.
pub fn of_set(method: Method) -> Option<Contract> {
    let asks = |rust| Contract::of(rust).runs(FINDS);
    let makes = |rust| Contract::of(rust).gives(Gives::Shared).runs(FINDS);
    let edits = |rust| Contract::change(rust, Moves::All).runs(FINDS);

    Some(match method {
        Method::Add => Contract::change("{0}.insert({1})", Moves::Nothing).uses(PUT).runs(FINDS),
        Method::Discard => edits("{0}.remove({&1})"),
        Method::Remove => edits("crn::remove_member({0}, {&1}, {line})"),
        Method::Pop => {
            Contract::change("crn::pop_member({0}, {line})", Moves::Last).gives(Gives::Pointer)
        }
        Method::Clear => Contract::change("{0}.clear()", Moves::All),
        Method::Copy => Contract::of("{0}.clone()").gives(Gives::Shared),

        Method::Update => edits("{0}.extend({1}.iter().cloned())").shares(),
        Method::IntersectionUpdate => edits("crn::intersect_set({0}, {1})"),
        Method::DifferenceUpdate => edits("crn::subtract_set({0}, {1})"),
        Method::SymmetricDifferenceUpdate => edits("crn::differ_set({0}, {1})").shares(),

        Method::Union => makes("{0} | {1}"),
        Method::Intersection => makes("{0} & {1}"),
        Method::Difference => makes("{0} - {1}"),
        Method::SymmetricDifference => makes("{0} ^ {1}"),
        Method::IsDisjoint => asks("{0}.is_disjoint({1})"),
        Method::IsSubset => asks("{0}.is_subset({1})"),
        Method::IsSuperset => asks("{0}.is_superset({1})"),
        not_of_sets!() => return None,
    })
}
