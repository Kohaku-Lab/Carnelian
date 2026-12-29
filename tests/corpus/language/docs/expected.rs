// Made by Carnelian from main.crn. Change that file, not this one.

//! Words of a text.
//!
//! Used by the report.

/// A word and how often it comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub count: i64,
}

impl Word {
    pub fn new(text: String, count: i64) -> Self {
        Self { text, count }
    }

    /// Counts it once more.
    pub fn more(&mut self) {
        self.count = (crn::int(self.count) + 1).at(15);
    }
}

/// The text has nothing in it.
#[derive(Debug)]
pub struct NoWords {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl NoWords {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for NoWords {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "NoWords" } else { &self.message })
    }
}

impl std::error::Error for NoWords {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

/// The words of a text, in their order.
///
/// For example:
///
/// ```text
///     words("a b")
/// ```
///
/// ```text
/// one | two
/// ```
pub fn words(text: &str) -> Result<Vec<Word>, NoWords> {
    let mut found = Vec::new();
    for &part in &crn::words(text) {
        found.push(Word::new(part.to_owned(), 1));
    }
    if found.is_empty() {
        return Err(NoWords::new("".to_owned()));
    }
    Ok(found)
}

pub fn poem() -> String {
    "Roses are red,\n  violets are \"blue\".\n".to_owned()
}

/// Does nothing yet.
pub fn nothing() {}

mod crn {
    /// A number while it is being calculated, or why there is none.
    pub struct Int(Result<i64, &'static str>);

    /// Begins a calculation.
    pub fn int(number: i64) -> Int {
        Int(Ok(number))
    }

    /// Why a calculation gives nothing.
    const TOO_LARGE: &str = "the result does not fit into int";

    impl Int {
        /// The result, or a stop that names the line.
        pub fn at(self, line: u32) -> i64 {
            match self.0 {
                Ok(number) => number,
                Err(why) => panic!("main.crn:{line}: {why}"),
            }
        }
    }

    macro_rules! steps {
        ($($name:ident $step:ident $with:expr;)*) => {$(
            impl std::ops::$name<Int> for Int {
                type Output = Int;

                fn $step(self, other: Int) -> Int {
                    Int(self.0.and_then(|a| other.0.and_then(|b| $with(a, b))))
                }
            }

            impl std::ops::$name<i64> for Int {
                type Output = Int;

                fn $step(self, other: i64) -> Int {
                    Int(self.0.and_then(|a| $with(a, other)))
                }
            }
        )*};
    }

    steps! {
        Add add |a: i64, b| a.checked_add(b).ok_or(TOO_LARGE);
        Sub sub |a: i64, b| a.checked_sub(b).ok_or(TOO_LARGE);
        Mul mul |a: i64, b| a.checked_mul(b).ok_or("the result does not fit into int; use bigint(a) * b");
    }

    impl std::ops::Neg for Int {
        type Output = Int;

        fn neg(self) -> Int {
            Int(self.0.and_then(|number| number.checked_neg().ok_or(TOO_LARGE)))
        }
    }

    /// The pieces of a text between its space.
    pub fn words(text: &str) -> Vec<&str> {
        let is_space = |one: char| match one {
            '\t'..='\r' | '\x1c'..=' ' => true,
            _ => one > '\x7f' && one.is_whitespace(),
        };

        // Most lines have no more words than there is room for here.
        let (mut found, mut from) = (Vec::with_capacity(8), 0);
        for (at, one) in text.char_indices().filter(|(_, one)| is_space(*one)) {
            if from < at {
                found.push(&text[from..at]);
            }
            from = at + one.len_utf8();
        }
        if from < text.len() {
            found.push(&text[from..]);
        }
        found
    }
}
