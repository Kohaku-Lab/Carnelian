//! What the variables of a function are called.

use std::collections::{HashMap, HashSet};

use crate::layout::{const_name, name};
use crate::program::{Function, Program, Role};
use crate::steps::{Body, Does, Kind, Line, Link, Make, Place, Slot, Step};
use crate::types::rust::{choose, RustKind};

/// The name of the object of a method where it cannot be `self`.
const THIS: &str = "this";

/// The names of a function, none of which stands for two things.
#[derive(Debug, Default)]
pub struct Names {
    slots: Vec<String>,
    taken: HashSet<String>,
    /// The names for what is in the slots that are open.
    open: HashMap<Slot, String>,
}

impl Names {
    /// Names for all slots. Those that somebody never looks at begin with `_`. The parameters have the names
    /// that the head of the function says.
    pub fn new(
        program: &Program,
        (function, anywhere): (&Function, &[bool]),
        body: &Body,
        unread: &[bool],
    ) -> Self {
        let is_anywhere = function.receiver.is_some() && anywhere.first() == Some(&true);
        let mut taken: HashSet<_> =
            program.consts.iter().map(|one| const_name(&one.name)).collect();
        taken.insert("drop".to_owned());

        let mut names =
            Self { slots: vec![String::new(); body.slots.len()], taken, open: HashMap::new() };
        let (given, others): (Vec<Slot>, Vec<Slot>) =
            (0..body.slots.len()).partition(|slot| body.slots[*slot].given.is_some());

        for slot in given {
            let is_me = matches!(function.vars.get(slot).map(|var| var.role), Some(Role::Me(_)));
            names.slots[slot] = match is_me {
                // A small value is there itself, and no reference to it.
                true if function.yields
                    || is_anywhere
                    || is_kept(&body.lines, slot)
                    || program.has_kinds(&body.slots[slot].ty) && is_value(&body.lines, slot)
                    || body.slots[slot].ty.is_plain() =>
                {
                    names.taken.insert(THIS.to_owned());

                    let is_unread = is_anywhere && unread[slot];
                    if is_unread {
                        format!("_{THIS}")
                    } else {
                        THIS.to_owned()
                    }
                }

                true => "self".to_owned(),
                false => names.choose(&written(body, slot), unread[slot]),
            };
        }

        called(&body.lines, &mut |function| {
            names.taken.insert(name(function));
        });
        names.taken.insert(THIS.to_owned());
        for slot in others {
            names.slots[slot] = names.choose(&written(body, slot), unread[slot]);
        }
        names
    }

    /// The name of a slot.
    pub fn of(&self, slot: Slot) -> &str {
        &self.slots[slot]
    }

    /// A name that nothing else has.
    pub fn fresh(&mut self, like: &str) -> String {
        self.choose(like, false)
    }

    /// The name for what is in a slot while that is open.
    pub fn opened(&mut self, slot: Slot) -> String {
        if let Some(name) = self.open.get(&slot) {
            return name.clone();
        }
        let like = format!("{}_", self.slots[slot].trim_start_matches('_'));
        let name = self.fresh(&like);
        self.open.insert(slot, name.clone());
        name
    }

    /// Whether this is the name for what is in a slot while that is open.
    pub fn is_open(&self, name: &str) -> bool {
        self.open.values().any(|one| one == name)
    }

    /// The object of a method, if it has another name than `self`.
    pub fn is_this(&self, slot: Slot) -> bool {
        self.slots[slot] == THIS
    }

    /// The names of what the program gives none, also while that is open.
    pub fn unnamed(&self, body: &Body) -> HashSet<String> {
        let is_unnamed = |slot: &Slot| match &body.slots[*slot].name {
            // What the compiler named has a number where it needs several.
            Some(name) => name.contains('.') && name.ends_with(|one: char| one.is_numeric()),
            None => true,
        };
        let slots = (0..self.slots.len()).filter(is_unnamed);
        let names = slots.flat_map(|slot| [Some(&self.slots[slot]), self.open.get(&slot)]);
        names.flatten().cloned().collect()
    }

    /// Takes a name for good.
    fn choose(&mut self, like: &str, is_unread: bool) -> String {
        let like = if is_unread { format!("_{like}") } else { like.to_owned() };
        let chosen = choose(&like, RustKind::Local, &self.taken);
        self.taken.insert(chosen.clone());
        chosen
    }
}

/// How a program or the compiler calls a slot. What the compiler named has a dot in its name.
fn written(body: &Body, slot: Slot) -> String {
    let kept = &body.slots[slot];
    match (&kept.name, &kept.kind) {
        (Some(name), _) => name.rsplit('.').next().unwrap_or(name).to_owned(),
        (None, Kind::Error(_)) => format!("error{slot}"),
        (None, _) => format!("t{slot}"),
    }
}

/// Whether a function in these lines keeps a slot.
fn is_kept(lines: &[Line], slot: Slot) -> bool {
    lines.iter().any(|line| {
        let keeps = match &line.step {
            Step::Make { what: Make::Closure { captures, .. }, .. } => captures.contains(&slot),
            _ => false,
        };
        keeps || line.step.below().into_iter().any(|lines| is_kept(lines, slot))
    })
}

/// Whether these lines use the object of a method for more than its fields and methods. Whoever gets it asks it
/// what it is.
pub fn is_value(lines: &[Line], slot: Slot) -> bool {
    lines.iter().any(|line| {
        let count = line.step.slots().iter().filter(|one| **one == slot).count();
        let is_field = |place: &Place| {
            place.root == slot && matches!(place.path.first(), Some(Link::Field(_)))
        };

        let is_plain = match &line.step {
            Step::Name { place, .. } | Step::Put { place, .. } => is_field(place),
            Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
                let is_method =
                    |does: &Does| matches!(does, Does::Method { name, .. } if name != "__eq__");
                args.first() == Some(&slot) && is_method(does.itself())
            }
            _ => false,
        };
        count > usize::from(is_plain)
            || line.step.below().into_iter().any(|lines| is_value(lines, slot))
    })
}

/// Gives the name of every function of the program that these lines call.
fn called(lines: &[Line], found: &mut dyn FnMut(&str)) {
    for line in lines {
        if let Step::Call { does, .. } | Step::Try { does, .. } = &line.step {
            if let Does::Function { name, .. } = does.itself() {
                found(name);
            }
        }
        line.step.below().into_iter().for_each(|lines| called(lines, found));
    }
}
