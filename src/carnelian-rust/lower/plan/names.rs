//! What each variable is called in Rust.

use std::collections::HashSet;

use crate::lower::names::{name, own_name};
use crate::lower::plan::uses::every_value;
use crate::program::{Expr, Function, Role, VarId, Variable};

/// The names of the variables of a function.
#[derive(Default)]
pub struct Names {
    names: Vec<String>,
    /// Every name that means something in the function.
    taken: HashSet<String>,
}

impl Names {
    /// Finds a name for each variable. Two may have the same as long as no other name means one of
    /// them: the later one hides the earlier, as it does in the program. None has that of a constant.
    pub fn new(function: &Function, consts: &HashSet<String>) -> Self {
        let vars = &function.vars;
        let mut functions = HashSet::new();
        every_value(&function.body, &mut |value| {
            functions.extend(value.functions().into_iter().map(name));
        });

        // A value that waits is needed only inside of its own block, but hides what is around it.
        let is_named = |var: &&Variable| var.role != Role::Waiting;
        let mut hidden = functions.clone();
        hidden.extend(vars.iter().filter(is_named).map(|var| own_name(&var.name)));
        hidden.extend(consts.iter().cloned());

        let mut taken = functions;
        taken.extend(vars.iter().map(|var| own_name(&var.name)));
        taken.extend(consts.iter().cloned());

        // What waits comes last, when all others have a name that it could hide.
        let mut found = Names { names: vec![String::new(); vars.len()], taken };
        let (named, waiting): (Vec<_>, Vec<_>) =
            vars.iter().enumerate().partition(|(_, var)| is_named(var));

        for (at, var) in named.into_iter().chain(waiting) {
            let rust = pick_name(vars, at, var, consts, &hidden, &found);
            found.taken.insert(rust.clone());
            if is_named(&var) {
                hidden.insert(rust.clone());
            }
            found.names[at] = rust;
        }
        found
    }

    /// The name of a variable.
    pub fn of(&self, var: VarId) -> String {
        self.names[var].clone()
    }

    /// Gives a variable another name, and gives back the one it had.
    pub fn rename(&mut self, var: VarId, rust: String) -> String {
        std::mem::replace(&mut self.names[var], rust)
    }

    /// A name that begins with `wanted` and means nothing yet.
    pub fn free(&self, wanted: &str) -> String {
        free(wanted, &self.taken)
    }

    /// A name that begins with `wanted`, meant nothing yet, and is taken from now on.
    pub fn fresh(&mut self, wanted: &str) -> String {
        let name = self.free(wanted);
        self.taken.insert(name.clone());
        name
    }

    /// Whether a value says the name `rust`, of a variable or a function.
    pub fn says(&self, value: &Expr, rust: &str) -> bool {
        value.vars().into_iter().any(|var| self.names[var] == rust)
            || value.functions().into_iter().any(|function| name(function) == rust)
    }
}

/// Chooses a Rust name for one variable, avoiding aliases, file constants, and escaped collisions.
fn pick_name(
    vars: &[Variable],
    at: usize,
    var: &Variable,
    consts: &HashSet<String>,
    hidden: &HashSet<String>,
    found: &Names,
) -> String {
    let own = own_name(&var.name);
    let same = || vars[..at].iter().filter(|other| other.name == var.name);
    let escaped_clash = !var.name.contains('.')
        && own != var.name
        && vars.iter().enumerate().any(|(i, other)| i != at && other.name == own);

    match var.role {
        Role::Me(_) => "self".to_owned(),
        Role::Waiting => free(&own, hidden),
        _ if same().any(|other| other.has_alias) => found.free(&own),
        _ if consts.contains(&own) || escaped_clash => found.free(&own),

        _ if var.name.contains('.') => {
            let clash = |other: &Variable| other.name != var.name && own_name(&other.name) == own;
            if vars.iter().any(clash) {
                found.free(&own)
            } else {
                own
            }
        }
        _ => own,
    }
}

/// A name that begins with `wanted` and is not among those that are taken.
fn free(wanted: &str, taken: &HashSet<String>) -> String {
    let mut name = wanted.to_owned();
    while taken.contains(&name) {
        name.push('_');
    }
    name
}
