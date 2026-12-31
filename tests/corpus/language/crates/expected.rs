// Made by Carnelian from main.crn. Change that file, not this one.

//! Finds things in texts with the crate `regex`.

#[derive(Clone, Debug)]
pub struct NoNumber {
    pub text: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl NoNumber {
    pub fn new(text: String) -> Self {
        Self { text, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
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
    let holds: bool = value.is_some();
    let found;
    if holds {
        let value = value.as_ref().unwrap_or_else(|| crn::nothing(13));
        found = value;
    } else {
        return Err(NoNumber::new(text.to_owned()));
    }
    crn::parse_int(&found.as_str().to_owned()).map_err(|error| NoNumber::new(text.to_owned()).because(error))
}

pub fn words(text: &str) -> Vec<String> {
    let word = crn::stop(regex::Regex::new("[a-z]+"), 18);
    word.find_iter(text).map(|value| {
        let found = &value;
        found.as_str().to_owned()
    }).collect()
}

/// The year of a date such as `2026-12-29`.
pub fn year(text: &str) -> Option<String> {
    let date = crn::stop(regex::Regex::new("(?P<year>[0-9]{4})-([0-9]{2})-([0-9]{2})"), 24);
    let parts = &date.captures(text);
    let Some(found) = parts.as_ref() else {
        return None;
    };
    let year: Option<regex::Match<'_>> = found.name("year");
    let month: Option<regex::Match<'_>> = found.get(crn::fit::<usize>(2, 30));
    if year.is_none() || month.is_none() {
        return None;
    }
    let other_year = year.as_ref().unwrap_or_else(|| crn::nothing(33));
    let text: String = other_year.as_str().to_string();
    let other_month = month.as_ref().unwrap_or_else(|| crn::nothing(33));
    let other_text: String = other_month.as_str().to_string();
    let year = year.as_ref().unwrap_or_else(|| crn::nothing(33));
    let other_text_: String = crn::count(year.start(), 33).to_string();
    let month = month.as_ref().unwrap_or_else(|| crn::nothing(33));
    Some(format!("{}/{} at {} to {}", text, other_text, other_text_, crn::count(month.end(), 33)))
}

/// Matches any of these words.
pub fn pattern(words: &[String]) -> Result<regex::Regex, regex::Error> {
    let escaped: Vec<String> = words.iter().map(String::as_str).map(|word| regex::escape(word)).collect();
    regex::Regex::new(&escaped.join("|"))
}

pub fn count(pattern: &regex::Regex, text: &str) -> i64 {
    let mut total: i64 = 0;
    'way2: {
        for value in pattern.find_iter(text) {
            let found = &value;
            total = (crn::int(total) + crn::count(found.len(), 45)).at(45);
        }
        break 'way2;
    }
    total
}

pub fn longest(pattern: &regex::Regex, text: &str) -> String {
    let mut best: String = "".to_owned();
    'way2: {
        for (at, value) in (0_i64..).zip(pattern.find_iter(text)) {
            let found = &value;
            if crn::count(found.len(), 52) > (best.chars().count() as i64) {
                best = format!("{} ({})", found.as_str(), at);
            }
        }
        break 'way2;
    }
    best
}

pub fn shown(found: &Option<regex::Match<'_>>) -> String {
    if let Some(found_) = found.as_ref() { found_.as_str().to_owned() } else { "nothing".to_owned() }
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
    comma.split(text).map(|value| value.to_owned()).collect()
}

pub fn any_of(patterns: &crn::Shared<Vec<regex::Regex>>, text: &str) -> bool {
    patterns.borrow().iter().any(|one| one.is_match(text))
}

pub fn tell(wrong: &str) -> Result<String, regex::Error> {
    let words: Vec<String> = vec!["a.b".to_owned(), "c".to_owned()];
    let made = pattern(&words)?;
    let both: crn::Shared<Vec<regex::Regex>> = crn::shared(vec![made.clone(), regex::Regex::new(wrong)?]);
    Ok(format!("{} {} {}", count(&made, "a.b axb c").to_string().as_str(), crn::bool_text(any_of(&both, "zz")), longest(&made, "c a.b").as_str()))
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
    if let Some(found) = found.as_ref() {
        out.push(found.as_str().to_owned());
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
            for value in word.find_iter(&looked) {
                let found = &value;
                if crn::count(found.start(), 110) > 0 {
                    return looked;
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

    /// Whether Python writes this character without an escape.
    fn is_printable(one: char) -> bool {
        if one.is_ascii() {
            return !one.is_ascii_control();
        }
        let code = one as u32;
        let after = PRINTABLE.partition_point(|&(start, _)| start <= code);
        let (mut start, lengths) = PRINTABLE[after - 1];

        let mut shown = true;
        let mut length = 0;

        for &digit in lengths {
            length = length * 16 + u32::from(digit.to_ascii_uppercase() - b'A');
            if digit.is_ascii_uppercase() {
                start += length;
                if code < start {
                    return shown;
                }
                shown = !shown;
                length = 0;
            }
        }
        shown
    }

    /// Python 3.13 printable runs (Unicode 15.1.0), from scripts/printable.py.
    const PRINTABLE: &[(u32, &[u8])] = &[
        (32, b"fPcCMBcmKCGEHBBBbEBbiNBcGCdCCDBdHIbLEGbBbGBmA"),
        (1758, b"dACdLCgFOdLCdBCPBbMCBBLFbPJeKBkBBICCCbGBH"),
        (2482, b"BDECJCCCEIBECBFCbJCDBGECCbGBHBCBC"),
        (2616, b"CCBBFECCDDBHEBBHbBKDBJBDBbGBHBCBF"),
        (2748, b"KBDBDCBPECMHHBDBICCCbGBHBCBFCJCC"),
        (2891, b"DHDECBFCbCKCBGDDBEDCBBBCDCDDDMEF"),
        (3014, b"DBECBGBObFFNBDBbHBbACJBDBEHCBDCBCE"),
        (3174, b"KHbGBDBbHBKBFCJBDBEHCGCBECKBDMNBD"),
        (3346, b"dDBDBGEbACbKBDBbCDbIBJBBCHDBEGBBBIGK"),
        (3570, b"DMdKEbNcFCBBBFBbIBBBbHCFBBBHBKCEcAeIBcE"),
        (3953, b"cHBcEBPBNcFmGBBFBCbhJBECHBBBECcJBECcBBE"),
        (4792, b"HBBBECPBdJBECeDCcADbKGfGCGCciABbMDfJHbGJbI"),
        (5952, b"bEMNBDBCMfOCKGKGOBLGfJHcLFeGKbPBMEMEB"),
        (6468, b"cKCFLcMEbKGLDdOCeBBbNCLGKGOCbPdBeNDcPBhEIdM"),
        (7227, b"PDdMHcLCLIcLFcbGCGCcGCGCIBBBBBBBbPCdFBP"),
        (8134, b"OCGBbDCDBJbBbIIcPbBCCbLBNDcBPcBPiMEcjHbJLbFhbE"),
        (11126, b"cABbfNFcNBBFBCdIHCObIJHBHBHBHBHBHBHBH"),
        (11744, b"hOcCbKBfJMnGbKbABdPBfGCgHFcLBfOBfELdABhcgNDdHJbfMbElI"),
        (42752, b"mLFCBBBFbIdLDKGdIIeGIMGhELbODeOBLEcBBdHJO"),
        (43600, b"KCgHbIbMKGCGCGJHBHBdMEhOCKGclkEMbHEdBcbaEbgOCgK"),
        (64256, b"HMFFbKBFBBBCBCBhNbAblNCdGHBcAcKGdDBbDBEEF"),
        (65142, b"iHElODGCGCGCDDHBHNCCMBbKBbDBCBPCOcChL"),
        (65792, b"DEcNDfIBNDBcPcOiCbNDdBPbMEcEJbOFcLFbOBcFEOcKjO"),
        (66720, b"KGcEEcEEcIIdELMBPBHBCBLBPBHBCeDbdHJbGKI"),
        (67456, b"GBcKBJeFGCBBcMBCDBCbHBeIIJdAbDBCFcBDbLFB"),
        (67968, b"dIEbECdCBCFIBDBbNCDEKHJHeAcAcHEMJdGDbNCbL"),
        (68472, b"bKHEMHfAeJdHdDNdDHcOIKbcGbPBcKBDCCeLcLIcKbGbKcGbM"),
        (69600, b"bHJeOEcEJdOBFNbJHKGdFBbCIcHJgABbELbCBcPdOHBB"),
        (70282, b"EBPBLGdLFKGEBICCCbGBHBCBFBKCCCDCB"),
        (70487, b"BFHCHDFiLfMBFbOeIIKkGdGCcGcCeFLKGNbDdKGKdGbL"),
        (71453, b"PEbHlJdMgEfDMICBCIBCBbOBCCMJKeGICcOCLbLeI"),
        (72272, b"fDNeJHKpGJBcNBOKbNDcACbGBOeJHBCBcMDBBCBJ"),
        (73040, b"KGGBCBcFBCBGHKbdGbJHbBBcJDbMfGBPdCNdjLgGgPBF"),
        (74880, b"mEkeMgDNedAbAbGpkKceHcblJcdJHbPBKEfBBKGbOCGKeGKKBHBbF"),
        (93053, b"bDclAfLgFeLEdJHbBeAFLCObhpIIenGcKJccoHEBHBCBbcDPBbND"),
        (110933, b"BOEIbiMjaEgLFNDJHKCEbcgAcOCbHJhEdMpGKcHCeKIhAbFeG"),
        (119488, b"bEMbEMfHJbJiHfFBeHBCCBCCCEBMBBBHBeBBECI"),
        (120086, b"HBbMBEBFBBDHBbfECbcECclOPFBPefAbPGGnFHBbBCH"),
        (122915, b"CBFFdOcBBhAcNDOCKECbeAbPbBdKFBbnAcKcoGHBEBCBP"),
        (124928, b"mFCbAcJeMEKECdbBeEeMdNmCEBbLBCBBCBBKBEBBBB"),
        (126530, b"BEBBBBBBDBCBBCBBBBBBBBBBCBBCEBH"),
        (126580, b"EBEBBBKBbBFDBFBbBdECbaOcMEgEMPCPBPBcFKkO"),
        (127462, b"bNNcMEJHCOGjKdnIEbBDNDhHEfPGMEBPMEdIIKGcI"),
        (129168, b"bOCCeObfEMOCNDJHcOBHIOEJHJHjDBdHcFKeaGkgoAcAbadK"),
        (177984, b"nOCbgiCObndBPcgOjkCcbOfoCbdeLFbagAknnfApA"),
    ];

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
