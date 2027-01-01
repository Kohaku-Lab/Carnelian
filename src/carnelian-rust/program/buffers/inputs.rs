//! The input lists a Python call can borrow as fixed-size native slices.

use std::collections::{BTreeMap, BTreeSet};

use super::uses::{Analysis, Uses};
use crate::program::{Function, Mode, Param, Program};
use crate::source::SourceFile;
use crate::types::Type;

/// The operation permitted on the storage supplied by Python.
#[derive(Clone, Debug)]
pub enum Access {
    Read,
    /// A list may share a handle with a separate mutable list while another input is an array.
    Live,
    Write,
    Copy,
    Refuse(String),
}

/// The private entry and the numeric arguments it can receive.
#[derive(Clone, Debug, Default)]
pub struct Buffers {
    pub entry: String,
    pub inputs: BTreeMap<usize, (&'static str, Access)>,
    pub helpers: BTreeSet<String>,
}

impl Buffers {
    /// Whether a reference to external storage can live during this call.
    pub fn borrows(&self) -> bool {
        self.inputs
            .values()
            .any(|(_, how)| matches!(how, Access::Read | Access::Live | Access::Write))
    }

    /// Only exports and the helper calls that receive their slices need a second entry.
    pub fn plan(program: &Program, file: &SourceFile) -> BTreeMap<String, Self> {
        let mut plans = BTreeMap::new();
        let mut names: BTreeSet<_> = program.functions.iter().map(|f| f.name.clone()).collect();
        let mut pending: Vec<_> = program.functions.iter().filter(|f| f.is_python).collect();
        let mut analysis = Analysis::default();
        while let Some(one) = pending.pop() {
            if plans.contains_key(&one.name) {
                continue;
            }
            let mut plan = Self::default();

            for (at, param) in one.params.iter().enumerate() {
                let Some(element) = number(param) else { continue };
                let uses = analysis.examine(program, one, Some(at));
                let how = access(file, param, &uses);
                if matches!(how, Access::Read | Access::Live | Access::Write) {
                    plan.helpers.extend(uses.helpers);
                }
                plan.inputs.insert(at, (element, how));
            }

            if plan.inputs.is_empty() {
                continue;
            }
            if one.is_python {
                plan.keep_aliases(&one.params);
            }

            let mut name = format!("__crn_slice_{}", one.name);
            while !names.insert(name.clone()) {
                name.push('_');
            }
            plan.entry = name;
            pending.extend(program.functions.iter().filter(|f| plan.helpers.contains(&f.name)));
            plans.insert(one.name.clone(), plan);
        }
        plans
    }

    /// Methods use their regular Rust entry and cannot lend a slice into it.
    pub fn method(one: &Function) -> Option<Self> {
        let mut plan = Self::default();
        for (at, param) in one.params.iter().enumerate() {
            let Some(ty) = number(param) else { continue };
            let why = "this method takes a list, not an array; pass a list";
            plan.inputs.insert(at, (ty, Access::Refuse(why.into())));
        }
        (!plan.inputs.is_empty()).then_some(plan)
    }

    /// Reborrow a shared list at each use, not once around the entire call.
    fn keep_aliases(&mut self, params: &[Param]) {
        let borrowed =
            self.inputs.values().filter(|(_, how)| matches!(how, Access::Read | Access::Write));
        if borrowed.count() < 2 {
            return;
        }

        for (&at, (_, how)) in &mut self.inputs {
            let p = &params[at];
            let changes = |q: &Param| q.mode == Mode::Mutable && !q.is_view && q.ty == p.ty;
            if matches!(how, Access::Read) && !p.is_view && params.iter().any(changes) {
                *how = Access::Live;
            }
        }
    }
}

/// The exact Rust scalar representation, not Python's integer or float family.
pub(super) fn number(param: &Param) -> Option<&'static str> {
    if param.passing.collects() {
        return None;
    }
    let Type::List(item) = &param.ty else { return None };
    match item.as_ref() {
        Type::Float => Some("f64"),
        Type::Int => Some("i64"),
        Type::Sized(size) => Some(size.name()),
        _ => None,
    }
}

/// Ownership, retention and operations requiring a growable vector are distinct cases.
fn access(file: &SourceFile, p: &Param, uses: &Uses) -> Access {
    if p.mode == Mode::Take {
        return Access::Copy;
    }
    if p.mode == Mode::Mutable && !p.is_view {
        let why = format!("use `mutable {}: view {}` for an array or pass a list", p.name, p.ty);
        return Access::Refuse(why);
    }

    if let Some(span) = uses.resize {
        let line = file.place(span.start).line;
        return Access::Refuse(format!("{}:{line} may change the length; pass a list", file.name));
    }
    if uses.kept && !p.is_view {
        return Access::Copy;
    }

    if uses.opaque || uses.kept {
        return Access::Refuse("cannot borrow an array across this call; pass a list".into());
    }
    if p.mode == Mode::Mutable {
        Access::Write
    } else {
        Access::Read
    }
}
