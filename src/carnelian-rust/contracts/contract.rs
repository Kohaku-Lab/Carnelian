//! What one operation does with what it gets, and how Rust writes it.

/// What the caller does with a producer handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Iteration {
    Next,
    Default,
    Optional,
    Close,
    Release,
    Widen,
}

/// What an operation does with one argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// It looks at it while it runs.
    Look,
    /// It changes it while it runs.
    Change,
    /// Somebody has the same object after it.
    Keep,
    /// It works with the very thing, and nobody has that object because of it.
    Reuse,
    /// It gets the thing itself, and nobody else has it.
    Take,
}

impl Use {
    /// Whether another concurrent call must not see this argument.
    pub fn exclusive(self) -> bool {
        matches!(self, Self::Change | Self::Take)
    }
}

/// Which things in the first argument have another place afterwards, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    Nothing,
    /// The last one.
    Last,
    /// The one with the number in this argument, and all behind it.
    Behind(usize),
    /// The one for the key in this argument.
    Key(usize),
    /// The two with the numbers in these arguments.
    Both(usize, usize),
    All,
}

/// What comes of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Nothing,
    /// A value that never changes.
    Value,
    /// Something new that nobody else has.
    New,
    /// Something as it is kept, which others may have, too.
    Pointer,
    /// Something new with the same things in it that are in the arguments.
    Shared,
    /// What stands in this argument.
    Part(usize),
    /// This argument, or what stands in the first one.
    PartOr(usize),
    /// One of the arguments.
    OneOf,
    /// A stretch of the text or the bytes in this argument.
    Piece(usize),
}

/// A method of a class of the program that runs meanwhile, where the class has one of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    Equals,
    Hashes,
    Orders,
    Shows,
    /// A function that the program gives.
    Calls,
}

/// An operation: a row of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    /// For each argument. The last one stands for all behind it.
    pub uses: Vec<Use>,
    pub moves: Moves,
    pub gives: Gives,
    /// Whether the things in an argument are in something else afterwards, too.
    pub shares: bool,
    /// All arguments the result borrows until its last use, including a receiver at zero.
    pub borrows: Vec<usize>,
    pub runs: &'static [Runs],
    /// Whether it may give an error of the language instead.
    pub fails: bool,
    /// The Rust, with `{0}` for the first argument, `{*}` for all of them, `{1|-1}` for one that may be
    /// missing, `{&1}` for one that is only compared, `{?1}` for an `Option` of it, and `{line}` for the
    /// place that a stop names. A word such as `{0:shown}` or `{order}` stands for what the type decides
    /// all the way down. It is empty for what `steps` writes as steps of its own.
    pub rust: &'static str,
}

impl Contract {
    /// An operation that looks at everything and gives a value. Nothing in it can get another place.
    pub fn of(rust: &'static str) -> Self {
        let (moves, gives) = (Moves::Nothing, Gives::Value);
        let (shares, fails) = (false, false);
        let (uses, borrows) = (vec![Use::Look], Vec::new());
        Self { uses, moves, gives, shares, borrows, runs: &[], fails, rust }
    }

    /// A manual request consumes its private handle, not other names for that iterator.
    pub fn iteration(action: Iteration, first: &crate::types::Type) -> Self {
        use Iteration::*;
        let gives = match action {
            Close | Release => Gives::Nothing,
            Next | Optional | Default if first.yields_owned() => Gives::New,
            _ => Gives::Pointer,
        };

        let row = Self::of("{iterate}").uses(&[Use::Keep]).gives(gives).runs(&[Runs::Calls]);
        match first {
            crate::types::Type::Iterator(one) if !one.raises.is_empty() && action != Widen => {
                row.fails()
            }
            _ => row,
        }
    }

    /// The two fresh lists in a template literal. Each list already keeps its items.
    pub fn template() -> Self {
        Self::of("carnelian_std::Template::new({0}, {1})").uses(&[Use::Take]).gives(Gives::Shared)
    }

    /// A read-only sequence lent by the template until its last use.
    pub fn sequence() -> Self {
        Self { borrows: vec![0], ..Self::of("").gives(Gives::Part(0)) }
    }

    /// The same for one that changes the first argument and gives nothing. What has another place
    /// afterwards cannot be seen in the Rust, so each of them says it.
    pub fn change(rust: &'static str, moves: Moves) -> Self {
        let uses = vec![Use::Change, Use::Look];
        Self { uses, moves, gives: Gives::Nothing, ..Self::of(rust) }
    }

    /// A function value runs user code and may retain any argument after the callee.
    pub fn callback(signature: &crate::types::Signature) -> Self {
        let call =
            Self::of("").uses(&[Use::Look, Use::Keep]).gives(Gives::Pointer).runs(&[Runs::Calls]);
        if signature.raises.is_empty() {
            call
        } else {
            call.fails()
        }
    }

    /// What it does with each argument. One that changes the first is made by `change`.
    pub fn uses(mut self, uses: &[Use]) -> Self {
        debug_assert!(uses[0] != Use::Change || self.changes(), "`{}` says no moves", self.rust);
        self.uses = uses.to_vec();
        self
    }

    /// What comes of it.
    pub fn gives(mut self, gives: Gives) -> Self {
        self.shares |= gives == Gives::Shared;
        self.gives = gives;
        self
    }

    /// The things in an argument are in the first one afterwards, too.
    pub fn shares(mut self) -> Self {
        self.shares = true;
        self
    }

    /// The methods of the program that it may run.
    pub fn runs(mut self, runs: &'static [Runs]) -> Self {
        self.runs = runs;
        self
    }

    /// It may give an error.
    pub fn fails(mut self) -> Self {
        self.fails = true;
        self
    }

    /// What it does with the argument at a place.
    pub fn use_of(&self, at: usize) -> Use {
        let last = self.uses.last().copied().unwrap_or(Use::Look);
        self.uses.get(at).copied().unwrap_or(last)
    }

    /// Whether it changes the first argument.
    pub fn changes(&self) -> bool {
        self.use_of(0) == Use::Change
    }

    /// Whether what it gives still stands in the first argument.
    pub fn leaves_it(&self) -> bool {
        self.gives == Gives::Pointer && self.moves == Moves::Nothing
    }

    /// Whether it may stop the program, with the line that it stands in.
    pub fn stops(&self) -> bool {
        self.rust.contains("{line}")
    }
}
