//! How arguments, fields and results cross the boundary.

use crate::form::rust::Expr;
use crate::program::Passing;
use crate::types::Type;

/// What a function takes, or a class holds.
#[derive(Clone, Debug)]
pub struct PyParam {
    pub passing: Passing,
    /// Its name in Rust.
    pub name: String,
    /// Its name in the program.
    pub written: String,
    pub ty: Type,
    /// The Rust type of a value that somebody owns.
    pub rust: String,
    pub way: Way,
    /// Whether Rust borrows just the contents of this collection.
    pub is_view: bool,
    pub default: Option<PyDefault>,
    /// The parameters before the call that change what could also be in this one. `self` is the object of a
    /// method.
    pub meets: Vec<String>,
    /// Whether it is a field that others may use.
    pub is_public: bool,
    /// Whether it is a field that is none of what makes an object.
    pub is_hidden: bool,
}

/// The value when Python gives none.
#[derive(Clone, Debug)]
pub struct PyDefault {
    pub value: Expr,
    /// How the program writes it.
    pub written: String,
}

/// How an argument comes from Python to a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// As a value of its own.
    Value,
    /// As a text that is only read.
    Text,
    /// As a value of its own that is only read.
    Look,
    /// As a value of its own or `None`, that is only read.
    Maybe,
    /// As the object that Python has, to be read.
    Object,
    /// As the object that Python has, lent to be changed.
    ChangedObject,
    /// As a value of its own that goes back into the list of Python.
    ChangedList,
    /// As a value of its own that goes back into the dict of Python.
    ChangedDict,
    /// As a value of its own that goes back into the set of Python.
    ChangedSet,
    /// As a thing that can stand right inside of another one.
    Placed(Placing),
}

/// What a function does with a thing that can stand right inside of another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    /// It has the thing from now on.
    Take,
    /// It may keep the list or dict, which gets a pointer of its own.
    Keep,
    /// It uses the thing while it runs, by the way to where it stands.
    Anywhere,
    /// It only looks at the data.
    Look,
    /// It changes the data, and nothing in it moves.
    Change,
    /// It changes the data, and may move what stands in it.
    Move,
}

impl Way {
    /// Whether the call changes a list, a dict or a set of Python.
    pub fn is_changed(self) -> bool {
        matches!(self, Way::ChangedList | Way::ChangedDict | Way::ChangedSet)
    }

    /// Whether an argument leaves Python.
    pub fn takes(self) -> bool {
        matches!(self, Way::Placed(Placing::Take | Placing::Keep))
    }

    /// Whether it comes as a thing that can stand right inside of another one.
    pub fn is_placed(self) -> bool {
        matches!(self, Way::Placed(_))
    }
}

/// How much of a result nobody else has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owns {
    Nothing,
    /// The list or dict, and not what is in it.
    Outside,
    All,
}

impl PyParam {
    /// The place of a bare star before the keyword-only arguments, if needed.
    pub fn star_before(params: &[Self]) -> Option<usize> {
        let at = params.iter().position(|one| one.passing != Passing::Either)?;
        (params[at].passing == Passing::Keyword).then_some(at)
    }

    /// Whether the object of Python is needed beside its value.
    pub fn is_kept(&self) -> bool {
        !self.meets.is_empty() && !self.way.is_changed()
    }

    /// Whether it comes as `crn::Given`, which knows more than PyO3 or keeps the object.
    pub fn is_given(&self) -> bool {
        if self.passing.collects() || self.way.is_placed() {
            return false;
        }
        let has_own = self.ty.has(&|ty| {
            matches!(ty, Type::BigInt | Type::Dict(..) | Type::Set(_) | Type::Distinct(..))
                || matches!(ty, Type::Class(..) | Type::List(_) | Type::Enum(_))
        });
        self.is_kept() || self.rust.starts_with("Option<Box<") || has_own && !self.way.is_changed()
    }

    /// Its name in Python.
    pub fn python(&self) -> &str {
        &self.written
    }
}
