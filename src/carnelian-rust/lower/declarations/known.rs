//! What is known while a program is lowered.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::check::methods_name;
use crate::lower::errors::set_names;
use crate::lower::failing::{AtLast, Looping, Trying};
use crate::lower::forms::Helper;
use crate::lower::named::variants_of;
use crate::lower::names::type_name;
use crate::lower::plan::Plan;
use crate::lower::values::Rep;
use crate::program::{self, Program, VarId};
use crate::source::SourceFile;
use crate::types::Type;

/// What the lowering knows while it goes through a program.
pub struct Lowerer<'a> {
    pub file: &'a SourceFile,
    /// Whether nobody keeps that file, so that no message may name it.
    pub stands_alone: bool,
    /// The helpers the program needs so far.
    pub helpers: BTreeSet<Helper>,
    /// What is known about the function at hand.
    pub plan: Plan,
    /// How each of its variables is held.
    pub reps: Vec<Rep>,
    /// The type of each of them.
    pub types: Vec<Type>,
    /// Those that are references to something small.
    pub derefs: HashSet<VarId>,
    /// The variables whose names mean the value in them, which is not `None`, and how that is held.
    pub asked: HashMap<VarId, Rep>,
    /// The type of what the function raises, if it raises something.
    pub raises: Option<String>,
    /// The type of what the function gives, with its errors.
    pub result: Option<String>,
    /// Whether that type is for several errors.
    pub raises_several: bool,
    /// The path of each type of a crate that has a name in the program.
    pub imports: BTreeMap<String, String>,
    /// The names of the fields of each class.
    pub field_names: HashMap<String, Vec<String>>,
    /// The traits of other files that methods belong to, and those that this file calls.
    pub brought: BTreeMap<(String, String), String>,
    pub uses: BTreeSet<String>,
    /// The traits for the methods that a type gets which is not of this file.
    pub far: HashMap<(String, String), String>,
    /// Whether a function writes values of a type that is chosen later.
    pub has_open_text: bool,
    /// The types of the fields of each class.
    pub fields: HashMap<String, Vec<Type>>,
    /// The parts of each variant of an enum, by the names of both.
    pub variants: HashMap<(String, String), Vec<program::Param>>,
    /// The classes that are errors.
    pub errors: HashSet<String>,
    /// The classes and enums that the program writes as text.
    pub shown: BTreeSet<String>,
    /// The types for the errors of the functions that raise several, by the names of these.
    pub sets: HashMap<String, String>,
    /// The functions with several errors that are passed on, with these errors, and the types they
    /// turn into.
    pub conversions: BTreeSet<((String, Vec<String>), String)>,
    /// The types that other files have for a text which is no number, and that become the one of this file.
    pub parses: BTreeSet<String>,

    /// Every `try` around the line at hand, the lines behind each `finally` around it, and the loops.
    pub tries: Vec<Trying>,
    pub at_last: Vec<AtLast>,
    pub loops: Vec<Looping>,
    /// How many blocks with a label are around it, and how many loops the function has so far.
    pub blocks: usize,
    pub count_of_loops: usize,
    /// What the error of each `except` around is called.
    pub causes: Vec<String>,
}

impl<'a> Lowerer<'a> {
    /// What is known before the first line of a program.
    pub fn new(program: &Program, file: &'a SourceFile, stands_alone: bool) -> Self {
        let classes = || program.classes.iter().chain(&program.others);
        let fields = classes().map(|class| {
            let types = class.fields.iter().map(|field| field.ty.clone());
            (class.name.clone(), types.collect())
        });

        let field_names = classes().map(|class| {
            let names = class.fields.iter().map(|field| field.name.clone());
            (class.name.clone(), names.collect())
        });
        let errors = classes().filter(|class| class.is_error);

        let mut functions = program.all_functions();
        let has_open_text = functions.any(|(one, _)| one.generics.iter().any(|one| one.can.text));

        Self {
            file,
            stands_alone,
            helpers: BTreeSet::new(),
            plan: Plan::default(),
            reps: Vec::new(),
            types: Vec::new(),
            derefs: HashSet::new(),
            asked: HashMap::new(),
            raises: None,
            result: None,

            raises_several: false,
            imports: program.imports.clone(),
            field_names: field_names.collect(),
            brought: program.brought.clone(),
            uses: BTreeSet::new(),
            far: far(program),
            has_open_text,

            fields: fields.collect(),
            variants: variants_of(program).into_iter().collect(),
            errors: errors.map(|class| class.name.clone()).collect(),
            shown: BTreeSet::new(),
            sets: set_names(program).into_iter().chain(program.sets.clone()).collect(),
            conversions: BTreeSet::new(),
            parses: BTreeSet::new(),

            tries: Vec::new(),
            at_last: Vec::new(),
            loops: Vec::new(),
            blocks: 0,
            count_of_loops: 0,
            causes: Vec::new(),
        }
    }
}

/// The trait of each method that a type of the language or of a crate gets, by its key and its name.
fn far(program: &Program) -> HashMap<(String, String), String> {
    let near = program.brought.iter().filter(|((of, _), _)| of.starts_with("::"));
    let near = near.map(|(key, of)| (key.clone(), type_name(of)));

    let own = program.added.iter().flat_map(|one| {
        let name = one.contract.as_deref().map_or_else(|| methods_name(&one.key), type_name);
        one.methods.iter().map(move |method| ((one.key.clone(), method.name.clone()), name.clone()))
    });
    near.chain(own).collect()
}
