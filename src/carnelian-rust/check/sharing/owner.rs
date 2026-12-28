//! Who else holds a value.

/// Who else holds a value itself, and who holds what is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    pub outer: Hold,
    pub inner: Hold,
}

/// Who holds something besides the variable at hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Hold {
    /// Nobody.
    Own,
    /// Whoever called the function.
    Caller,
    /// Something in this function, in words that follow the name of the variable.
    Shared(String),
}

impl Owner {
    /// Something new that nobody else has.
    pub fn alone() -> Self {
        Self { outer: Hold::Own, inner: Hold::Own }
    }

    /// Something that came in as a parameter.
    pub fn of_the_caller() -> Self {
        Self { outer: Hold::Caller, inner: Hold::Caller }
    }

    /// An item of something that is gone through.
    pub fn of_an_item() -> Self {
        let hold = Hold::Shared("is an item of another list".to_owned());
        Self { outer: hold.clone(), inner: hold }
    }

    /// Something that is also in the place `with`.
    pub fn also(with: &str) -> Self {
        Self { outer: Hold::is_also(with), inner: Hold::holds_also(with) }
    }
}

impl Hold {
    /// A value that is also in the place `with`.
    pub fn is_also(with: &str) -> Self {
        Hold::Shared(format!("is also {with}"))
    }

    /// A value with something in it that is also in the place `with`.
    pub fn holds_also(with: &str) -> Self {
        Hold::Shared(format!("holds something that is also {with}"))
    }

    /// Takes over `other`, unless somebody is noted already.
    pub fn add(&mut self, other: Hold) {
        if *self == Hold::Own {
            *self = other;
        }
    }
}
