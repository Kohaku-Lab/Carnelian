//! Which parameters stay with the caller, because the function only uses them while it runs.

use std::collections::{BTreeMap, BTreeSet};

use crate::homes::calls::Above;
use crate::homes::lent::holding::held;
use crate::homes::{name_of, Summaries};
use crate::program::{ExprKind, Function, Program};
use crate::steps::{Body, Does, Kept, Line, Slot, Step};
use crate::types::Type;

/// For each function, the places of the parameters that stay with the caller. One that is not here may
/// keep all that it gets.
pub type Lends = BTreeMap<String, BTreeSet<usize>>;

/// The place of the object that a method belongs to.
const ITSELF: usize = 0;

/// What the functions of a file only use while they run, and those of other files.
/// `below` is about methods of other files that may run in place of one here.
pub fn lends(
    program: &Program,
    bodies: &[(String, Body)],
    above: &Above,
    below: &[(String, BTreeSet<usize>)],
    summaries: &Summaries,
) -> Lends {
    let mut lends = candidates(program, bodies, summaries);

    let is_class = |method: &str| {
        let of = method.rsplit_once('.').map(|(class, _)| class);
        let mut all = program.classes.iter().chain(&program.others);
        of.is_some_and(|of| all.any(|one| one.name.path == of))
    };

    // One that hands it on keeps it if the other one does, until nothing new is found.
    loop {
        let mut is_done = true;
        for (name, body) in bodies {
            let kept = kept(body, &lends);
            let all = lends.entry(name.clone()).or_default();
            let count = all.len();
            all.retain(|slot| !kept.contains(slot));
            is_done &= all.len() == count;
        }

        // Whoever calls the one above may get this one. What stands right in something is of that very class, though,
        // and so its own methods run.
        let near = above
            .iter()
            .filter_map(|(name, above)| Some((lends.get(name)?.clone(), above.clone())));
        let far = below.iter().map(|(name, own)| (own.clone(), vec![name.clone()]));

        for (own, above) in near.chain(far).collect::<Vec<_>>() {
            for one in &above {
                let Some(all) = lends.get_mut(one) else { continue };
                let count = all.len();
                all.retain(|slot| *slot == ITSELF && is_class(one) || own.contains(slot));
                is_done &= all.len() == count;
            }
        }

        if is_done {
            return lends;
        }
    }
}

/// A comparison needs a shared handle even if nobody keeps it after the call.
fn candidates(program: &Program, bodies: &[(String, Body)], summaries: &Summaries) -> Lends {
    let mut lends = program.lends.clone();
    for (name, body) in bodies {
        let asked = &summaries[name].identities;
        let open = is_open(program, name);
        let allowed = given(body).filter(|at| !open && !asked.contains(at));
        lends.insert(name.clone(), allowed.collect());
    }

    for (one, class) in program.all_functions() {
        let Some(all) = lends.get_mut(&name_of(&one.name, class)) else { continue };
        // A producer, pending call or decorator can retain its arguments.
        if one.yields || one.is_async || !one.decorators.is_empty() {
            all.clear();
        }
    }
    lends
}

/// The parameters that are pointers.
fn given(body: &Body) -> impl Iterator<Item = Slot> + '_ {
    let is_pointer = |ty: &Type| {
        matches!(
            ty,
            Type::List(_) | Type::Set(_) | Type::Dict(..) | Type::Class(..) | Type::Rust(_)
        )
    };
    let is_given = |one: &Kept| one.given.is_some() && !one.is_own;
    let params = body.slots.iter().enumerate().filter(move |(_, one)| is_given(one));
    params.filter(move |(_, one)| is_pointer(&one.ty)).map(|(slot, _)| slot)
}

/// Whether a method does what a trait asks for, so that others may do it in their own way.
fn is_open(program: &Program, name: &str) -> bool {
    let Some((class, method)) = name.rsplit_once('.') else { return false };
    let is_it = |one: &Function| one.name == method;
    let is_added =
        program.added.iter().any(|one| one.key == class && one.methods.iter().any(is_it));

    // A getter has no other parameters whose ABI must agree across implementations.
    // On a concrete class we can prove whether that implementation keeps its receiver.
    let mut all = program.all_functions().filter(|(one, of)| is_it(one) && *of == Some(class));
    is_added
        || program.traits.iter().any(|one| one.name == class)
        || all.any(|(one, _)| {
            one.contract.is_some() && one.method_kind != crate::program::MethodKind::Property
        })
}

/// The slots of what somebody has after these steps.
fn kept(body: &Body, lends: &Lends) -> BTreeSet<Slot> {
    let mut kept = BTreeSet::new();
    find(body, &body.lines, lends, &mut kept);
    kept
}

/// Goes through these lines and the blocks below them.
fn find(body: &Body, lines: &[Line], lends: &Lends, kept: &mut BTreeSet<Slot>) {
    for line in lines {
        match &line.step {
            // Nobody knows what Rust does with it.
            Step::Rust(_) => kept.extend(given(body)),

            Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
                if let Does::Crate(call) = does.itself() {
                    let values = call.values().into_iter().zip(args);

                    for (i, (one, slot)) in values.enumerate() {
                        let read = i == 0
                            && call.receiver == Some(crate::imports::Receiver::Looks)
                            && call.borrows.is_empty()
                            && matches!(one.ty, Type::Rust(_));

                        if !read && !matches!(one.kind, ExprKind::Lend(_)) {
                            kept.insert(*slot);
                        }
                    }
                }
            }
            _ => {}
        }

        // Which method runs is only known for an object of that very class.
        let stays = |does: &Does, at: usize| {
            let is_exact =
                |slot: &Slot| matches!(body.slots[*slot].ty, Type::Class(..) | Type::Enum(_));
            let is_known =
                !matches!(does, Does::Method { .. }) || first(&line.step).is_some_and(is_exact);
            let known = does.name().and_then(|name| lends.get(&name));
            is_known && known.is_some_and(|all| all.contains(&at)) || does.views().contains(&at)
        };

        kept.extend(held(body, &line.step, &stays));
        line.step.below().into_iter().for_each(|below| find(body, below, lends, kept));
    }
}

/// The first argument of a call.
fn first(step: &Step) -> Option<&Slot> {
    match step {
        Step::Call { args, .. } | Step::Try { args, .. } => args.first(),
        _ => None,
    }
}
