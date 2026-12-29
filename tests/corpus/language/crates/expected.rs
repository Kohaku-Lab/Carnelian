// Made by Carnelian from main.crn. Change that file, not this one.

//! Finds things in texts with the crate `regex`.

#[derive(Debug)]
pub struct NoNumber {
    pub text: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl NoNumber {
    pub fn new(text: String) -> Self {
        Self { text, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for NoNumber {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "NoNumber(text={:?})", self.text)
    }
}

impl std::error::Error for NoNumber {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

/// The first number in a text.
pub fn first_number(text: &str) -> Result<i64, NoNumber> {
    let digits = crn::stop(regex::Regex::new("[0-9]+"), 12);
    let found = {
        let value = digits.find(text);
        if let Some(value) = value { value } else { return Err(NoNumber::new(text.to_owned())) }
    };
    Ok(crn::parse_int(found.as_str()).map_err(|cause| NoNumber::new(text.to_owned()).because(cause))?)
}

pub fn words(text: &str) -> Vec<String> {
    let word = crn::stop(regex::Regex::new("[a-z]+"), 18);
    let mut out = Vec::new();
    for found in word.find_iter(text) {
        out.push(found.as_str().to_owned());
    }
    out
}

/// The year of a date such as `2026-12-29`.
pub fn year(text: &str) -> Option<String> {
    let date = crn::stop(regex::Regex::new("(?P<year>[0-9]{4})-([0-9]{2})-([0-9]{2})"), 24);
    let parts = date.captures(text);
    let Some(parts) = parts.as_ref() else {
        return None;
    };
    let year = parts.name("year");
    let month = parts.get(2);
    if year.is_none() || month.is_none() {
        return None;
    }
    Some(format!("{}/{} at {} to {}", year.as_ref().unwrap().as_str(), month.as_ref().unwrap().as_str(), crn::count(year.as_ref().unwrap().start(), 33), crn::count(month.as_ref().unwrap().end(), 33)))
}

/// Matches any of these words.
pub fn pattern(words: &[String]) -> Result<regex::Regex, regex::Error> {
    let mut escaped = Vec::new();
    for word in words {
        escaped.push(regex::escape(word));
    }
    regex::Regex::new(&escaped.join("|"))
}

pub fn count(pattern: &regex::Regex, text: &str) -> i64 {
    let mut total = 0;
    for found in pattern.find_iter(text) {
        total = (crn::int(total) + crn::count(found.len(), 45)).at(45);
    }
    total
}

pub fn longest(pattern: &regex::Regex, text: &str) -> String {
    let mut best = "".to_owned();
    for (at, found) in (0_i64..).zip(pattern.find_iter(text)) {
        if crn::count(found.len(), 52) > best.chars().count() as i64 {
            best = format!("{} ({at})", found.as_str());
        }
    }
    best
}

pub fn shown(found: Option<&regex::Match>) -> String {
    if let Some(found) = found { found.as_str().to_owned() } else { "nothing".to_owned() }
}

/// What is found from the byte `at` on.
pub fn later(pattern: &regex::Regex, text: &str, at: i64) -> String {
    let line = format!("{text}?");
    let found = pattern.find_at(&line, crn::fit::<usize>(at, 64));
    let line_ = "!";
    format!("{}{line_}", shown(found.as_ref()))
}

pub fn pieces(text: &str) -> Vec<String> {
    let comma = crn::stop(regex::Regex::new(" *, *"), 70);
    let mut out = Vec::new();
    for one in comma.split(text) {
        out.push(one.to_owned());
    }
    out
}

pub fn any_of(patterns: &[regex::Regex], text: &str) -> bool {
    patterns.iter().any(|one| one.is_match(text))
}

pub fn tell(wrong: &str) -> Result<String, regex::Error> {
    let made = pattern(&vec!["a.b".to_owned(), "c".to_owned()])?;
    let both = vec![made.clone(), regex::Regex::new(wrong)?];
    Ok(format!("{} {} {}", count(&made, "a.b axb c"), crn::bool_text(any_of(&both, "zz")), longest(&made, "c a.b")))
}

/// The text with stars for what is found. `replace_all` takes many kinds of things, so it is called in Rust.
pub fn hidden(word: &regex::Regex, text: &str) -> String {
    word.replace_all(text, "***").into_owned()
}

/// What is found, and the text that it looks into, which is kept before that is over.
pub fn kept(word: &regex::Regex, start: &str) -> Vec<String> {
    let text = format!("{start}!");
    let found = word.find(&text);
    let mut out = vec![text.clone()];
    if let Some(found) = found.as_ref() {
        out.push(found.as_str().to_owned());
    }
    let text_ = "another";
    out.push(text_.to_owned());
    out.push(shown(found.as_ref()));
    out
}

/// The first line in which something is found, with a sign behind it.
pub fn first_line(word: &regex::Regex, lines: &[String]) -> String {
    for line in lines {
        let looked = format!("{line}.");
        for found in word.find_iter(&looked) {
            if crn::count(found.start(), 110) > 0 {
                return looked.clone();
            }
        }
    }
    "".to_owned()
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// The count as an int, or a stop that names the line when it does not fit into one.
    pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
        match count.try_into() {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {count} does not fit into int"),
        }
    }

    /// The number as an int of the size that is needed, if it is one of them.
    pub fn fit<T: TryFrom<i64>>(number: i64, line: u32) -> T {
        match T::try_from(number) {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {number} does not fit here"),
        }
    }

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

    /// A text could not be read as what it should be.
    #[derive(Debug)]
    pub struct ParseError {
        pub message: String,
    }

    impl std::fmt::Display for ParseError {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str(&self.message)
        }
    }

    impl std::error::Error for ParseError {}

    /// The int in a text, which may have space around it, a sign, and `_` between digits.
    pub fn parse_int(text: &str) -> Result<i64, ParseError> {
        let word = strip(text);
        let digits = word.strip_prefix(['+', '-']).unwrap_or(word);

        let is_int = digits.split('_').all(|part| {
            !part.is_empty() && part.bytes().all(|one| one.is_ascii_digit())
        });
        if !is_int {
            return Err(ParseError { message: format!("{text:?} is no int") });
        }

        let number = match word.contains('_') {
            true => word.replace('_', "").parse(),
            false => word.parse(),
        };
        number.map_err(|_| ParseError { message: format!("{text:?} does not fit into int") })
    }

    /// The value, or a stop that names the line, the error and what caused it.
    pub fn stop<T, E: std::error::Error>(result: Result<T, E>, line: u32) -> T {
        let error = match result {
            Ok(value) => return value,
            Err(error) => error,
        };

        let mut said = error.to_string();
        let mut cause = error.source();
        while let Some(one) = cause {
            said += &format!(": {one}");
            cause = one.source();
        }
        panic!("main.crn:{line}: {said}")
    }

    /// A text without the space at both ends.
    pub fn strip(text: &str) -> &str {
        text.trim_matches(|one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
    }
}
