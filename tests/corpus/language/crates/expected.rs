// Made by Carnelian from main.crn. Change that file, not this one.

//! Finds things in texts with the crate `regex`.

#[derive(Clone, Debug)]
pub struct NoNumber {
    pub text: String,
    cause: Option<std::rc::Rc<dyn std::error::Error>>,
}

impl NoNumber {
    pub fn new(text: String) -> Self {
        Self { text, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + 'static) -> Self {
        self.cause = Some(std::rc::Rc::new(cause));
        self
    }
}

impl std::fmt::Display for NoNumber {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "NoNumber(text={})", crn::repr(&self.text))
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
    let value = &digits.find(text);
    let t9: bool = value.is_some();
    let found;
    if t9 {
        let t10 = value.as_ref().unwrap_or_else(|| crn::nothing(13));
        found = t10;
    } else {
        return Err(NoNumber::new(text.to_owned()));
    }
    let t13: String = found.as_str().to_owned();
    let t14 = crn::parse_int(&t13).map_err(|error| NoNumber::new(text.to_owned()).because(error))?;
    Ok(t14)
}

pub fn words(text: &str) -> Vec<String> {
    let word = crn::stop(regex::Regex::new("[a-z]+"), 18);
    let mut t6: Vec<String> = Vec::new();
    'way2: {
        let mut t8 = (&word).find_iter(text);
        loop {
            let t9: Option<regex::Match<'_>> = t8.next();
            let Some(t10) = &t9 else {
                break;
            };
            let found = t10;
            t6.push(found.as_str().to_owned());
        }
        break 'way2;
    }
    t6
}

/// The year of a date such as `2026-12-29`.
pub fn year(text: &str) -> Option<String> {
    let date = crn::stop(regex::Regex::new("(?P<year>[0-9]{4})-([0-9]{2})-([0-9]{2})"), 24);
    let parts = &date.captures(text);
    if parts.is_none() {
        return None;
    }
    let t11 = parts.as_ref().unwrap_or_else(|| crn::nothing(29));
    let year: Option<regex::Match<'_>> = t11.name("year");
    let t14 = parts.as_ref().unwrap_or_else(|| crn::nothing(30));
    let month: Option<regex::Match<'_>> = t14.get(crn::fit::<usize>(2, 30));
    if year.is_none() || month.is_none() {
        return None;
    }
    let t21 = year.as_ref().unwrap_or_else(|| crn::nothing(33));
    let t23: String = t21.as_str().to_owned().as_str().to_string();
    let t24 = month.as_ref().unwrap_or_else(|| crn::nothing(33));
    let t26: String = t24.as_str().to_owned().as_str().to_string();
    let t27 = year.as_ref().unwrap_or_else(|| crn::nothing(33));
    let t29: String = crn::count(t27.start(), 33).to_string();
    let t30 = month.as_ref().unwrap_or_else(|| crn::nothing(33));
    Some(format!("{}/{} at {} to {}", t23, t26, t29, crn::count(t30.end(), 33)))
}

/// Matches any of these words.
pub fn pattern(words: &[String]) -> Result<regex::Regex, regex::Error> {
    let escaped: Vec<String> = words.iter().map(String::as_str).map(|word| regex::escape(word)).collect();
    regex::Regex::new(&escaped.join("|"))
}

pub fn count(pattern: &regex::Regex, text: &str) -> i64 {
    let mut total: i64 = 0;
    'way2: {
        let t5 = pattern;
        let mut t6 = t5.find_iter(text);
        loop {
            let t7: Option<regex::Match<'_>> = t6.next();
            let Some(t8) = &t7 else {
                break;
            };
            let found = t8;
            total = (crn::int(total) + crn::count(found.len(), 45)).at(45);
        }
        break 'way2;
    }
    total
}

pub fn longest(pattern: &regex::Regex, text: &str) -> String {
    let mut best: String = "".to_owned();
    'way2: {
        let t6 = pattern;
        let mut t7 = t6.find_iter(text);
        let mut t9: i64 = 0;
        loop {
            let t10: Option<regex::Match<'_>> = t7.next();
            let Some(t11) = &t10 else {
                break;
            };
            let t12: i64 = t9;
            t9 = (crn::int(t9) + 1_i64).at(51);
            let at: i64 = t12;
            let found = t11;
            if crn::count(found.len(), 52) > (best.chars().count() as i64) {
                best = format!("{} ({})", found.as_str().to_owned().as_str(), at);
            }
        }
        break 'way2;
    }
    best
}

pub fn shown(found: &Option<regex::Match<'_>>) -> String {
    if found.is_some() {
        let t3 = found.as_ref().unwrap_or_else(|| crn::nothing(58));
        t3.as_str().to_owned()
    } else { "nothing".to_owned() }
}

/// What is found from the byte `at` on.
pub fn later(pattern: &regex::Regex, text: &str, at: i64) -> String {
    let line: String = text.to_owned() + "?";
    let found = &pattern.find_at(&line, crn::fit::<usize>(at, 64));
    let line: &str = "!";
    shown(found) + line
}

pub fn pieces(text: &str) -> Vec<String> {
    let comma = crn::stop(regex::Regex::new(" *, *"), 70);
    let mut t6: Vec<String> = Vec::new();
    'way2: {
        let mut t8 = (&comma).split(text);
        loop {
            let t9: Option<String> = t8.next().map(|one| one.to_owned());
            let Some(t10) = &t9 else {
                break;
            };
            let one: &str = t10;
            t6.push(one.to_owned());
        }
        break 'way2;
    }
    t6
}

pub fn any_of(patterns: &crn::Shared<Vec<regex::Regex>>, text: &str) -> bool {
    patterns.borrow().iter().any(|one| one.is_match(text))
}

pub fn tell(wrong: &str) -> Result<String, regex::Error> {
    let t5: Vec<String> = vec!["a.b".to_owned(), "c".to_owned()];
    let made = pattern(&t5)?;
    let both: crn::Shared<Vec<regex::Regex>> = crn::shared(vec![made.clone(), regex::Regex::new(wrong)?]);
    Ok(format!("{} {} {}", count(&made, "a.b axb c").to_string().as_str(), crn::bool_text(any_of(&both, "zz")).to_string().as_str(), longest(&made, "c a.b").as_str()))
}

/// The text with stars for what is found. `replace_all` takes many kinds of things, so it is called in Rust.
pub fn hidden(word: &regex::Regex, text: &str) -> String {
    word.replace_all(text, "***").into_owned()
}

/// What is found, and the text that it looks into, which is kept before that is over.
pub fn kept(word: &regex::Regex, start: &str) -> Vec<String> {
    let text: String = start.to_owned() + "!";
    let found = &word.find(&text);
    let mut out: Vec<String> = vec![text.clone()];
    if found.is_some() {
        let t12 = found.as_ref().unwrap_or_else(|| crn::nothing(96));
        out.push(t12.as_str().to_owned());
    }
    let again = found;
    let text: &str = "another";
    out.push(text.to_owned());
    out.push(shown(again));
    out
}

/// The first line in which something is found, with a sign behind it.
pub fn first_line(word: &regex::Regex, lines: &[String]) -> String {
    for line in lines.iter().map(String::as_str) {
        let looked: String = line.to_owned() + ".";
        'way3: {
            let t14 = word;
            let mut t15 = t14.find_iter(&looked);
            loop {
                let t16: Option<regex::Match<'_>> = t15.next();
                let Some(t17) = &t16 else {
                    break;
                };
                let found = t17;
                if crn::count(found.start(), 110) > 0 {
                    return looked.clone();
                }
            }
            break 'way3;
        }
    }
    "".to_owned()
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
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

    /// A value as it is written in a program.
    pub fn repr<T: Repr + ?Sized>(value: &T) -> String {
        let mut out = String::new();
        value.write(&mut out);
        out
    }

    /// What can be written as in a program.
    pub trait Repr {
        /// Adds the value to a text.
        fn write(&self, out: &mut String);
    }

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    impl Repr for String {
        fn write(&self, out: &mut String) {
            self.as_str().write(out);
        }
    }

    impl Repr for str {
        fn write(&self, out: &mut String) {
            let quote = if self.contains('\'') && !self.contains('"') { '"' } else { '\'' };

            out.push(quote);
            for one in self.chars() {
                match one {
                    '\n' => *out += "\\n",
                    '\r' => *out += "\\r",
                    '\t' => *out += "\\t",
                    '\\' => *out += "\\\\",
                    _ if one == quote => out.extend(['\\', one]),
                    _ if is_printable(one) => out.push(one),

                    '\0'..='\u{ff}' => *out += &format!("\\x{:02x}", one as u32),
                    '\0'..='\u{ffff}' => *out += &format!("\\u{:04x}", one as u32),
                    _ => *out += &format!("\\U{:08x}", one as u32),
                }
            }
            out.push(quote);
        }
    }

    /// Whether a character is written as it is: all but controls, marks of format, private ones and
    /// spaces other than the one between words.
    fn is_printable(one: char) -> bool {
        !matches!(one,
            '\0'..='\u{1f}' | '\u{7f}'..='\u{a0}' | '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}'
            | '\u{6dd}' | '\u{70f}' | '\u{890}'..='\u{891}' | '\u{8e2}' | '\u{1680}' | '\u{180e}'
            | '\u{2000}'..='\u{200f}' | '\u{2028}'..='\u{202f}' | '\u{205f}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}' | '\u{3000}' | '\u{e000}'..='\u{f8ff}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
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
