// Made by Carnelian from main.crn. Change that file, not this one.

pub use crn::ParseError;

#[derive(Debug)]
pub struct ConfigError {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl ConfigError {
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

impl std::fmt::Display for ConfigError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "ConfigError" } else { &self.message })
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Debug)]
pub struct NotFound {
    pub name: String,
    pub tried: i64,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl NotFound {
    pub fn new(name: String, tried: i64) -> Self {
        Self { name, tried, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for NotFound {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&crn::repr(self))
    }
}

impl std::error::Error for NotFound {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

impl crn::Repr for NotFound {
    fn write(&self, out: &mut String) {
        *out += "NotFound(";
        *out += "name=";
        crn::Repr::write(&self.name, out);
        *out += ", tried=";
        crn::Repr::write(&self.tried, out);
        *out += ")";
    }
}

#[derive(Debug)]
pub struct BadCode {
    pub code: i64,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl BadCode {
    pub fn new(code: i64) -> Self {
        Self { code, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for BadCode {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "BadCode(code={:?})", self.code)
    }
}

impl std::error::Error for BadCode {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Debug)]
pub struct BadFlag {
    pub code: i64,
    pub ok: bool,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl BadFlag {
    pub fn new(code: i64, ok: bool) -> Self {
        Self { code, ok, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for BadFlag {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&crn::repr(self))
    }
}

impl std::error::Error for BadFlag {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

impl crn::Repr for BadFlag {
    fn write(&self, out: &mut String) {
        *out += "BadFlag(";
        *out += "code=";
        crn::Repr::write(&self.code, out);
        *out += ", ok=";
        crn::Repr::write(&self.ok, out);
        *out += ")";
    }
}

#[derive(Debug)]
pub enum LoadPortError {
    ConfigError(ConfigError),
    ParseError(ParseError),
}

impl std::fmt::Display for LoadPortError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadPortError::ConfigError(error) => error.fmt(out),
            LoadPortError::ParseError(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for LoadPortError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadPortError::ConfigError(error) => error.source(),
            LoadPortError::ParseError(error) => error.source(),
        }
    }
}

impl From<ConfigError> for LoadPortError {
    fn from(error: ConfigError) -> Self {
        LoadPortError::ConfigError(error)
    }
}

impl From<ParseError> for LoadPortError {
    fn from(error: ParseError) -> Self {
        LoadPortError::ParseError(error)
    }
}

#[derive(Debug)]
pub enum EverythingError {
    NotFound(NotFound),
    ParseError(ParseError),
    ConfigError(ConfigError),
}

impl std::fmt::Display for EverythingError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EverythingError::NotFound(error) => error.fmt(out),
            EverythingError::ParseError(error) => error.fmt(out),
            EverythingError::ConfigError(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for EverythingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            EverythingError::NotFound(error) => error.source(),
            EverythingError::ParseError(error) => error.source(),
            EverythingError::ConfigError(error) => error.source(),
        }
    }
}

impl From<NotFound> for EverythingError {
    fn from(error: NotFound) -> Self {
        EverythingError::NotFound(error)
    }
}

impl From<ParseError> for EverythingError {
    fn from(error: ParseError) -> Self {
        EverythingError::ParseError(error)
    }
}

impl From<ConfigError> for EverythingError {
    fn from(error: ConfigError) -> Self {
        EverythingError::ConfigError(error)
    }
}

impl From<LoadPortError> for EverythingError {
    fn from(error: LoadPortError) -> Self {
        match error {
            LoadPortError::ConfigError(error) => EverythingError::ConfigError(error),
            LoadPortError::ParseError(error) => EverythingError::ParseError(error),
        }
    }
}

pub fn load_port(path: &str) -> Result<i64, LoadPortError> {
    let text = crn::read_text(path).map_err(|cause| ConfigError::new("cannot read the config".to_owned()).because(cause))?;
    Ok(crn::parse_int(crn::strip(&text))?)
}

pub fn port_or_stop(path: &str) -> i64 {
    crn::stop(load_port(path), 25)
}

pub fn save(path: &str, text: &str) -> Result<(), std::io::Error> {
    crn::write_text(path, text)?;
    Ok(())
}

pub fn numbers(texts: &[String]) -> Result<Vec<i64>, ParseError> {
    let mut out = Vec::new();
    for text in texts {
        out.push((crn::int(crn::parse_int(text)?) * 2).at(33));
    }
    Ok(out)
}

pub fn by_number(texts: &[String]) -> Result<Vec<String>, ParseError> {
    let mut own = Vec::new();
    for text in texts {
        own.push(text.clone());
    }
    let mut keys = Vec::new();
    for text in own.iter() {
        keys.push(crn::parse_int(text)?);
    }
    crn::sort_by_keys(&mut own, keys, |&a, &b| b.cmp(&a));
    Ok(own)
}

pub fn named(name: &str) -> Result<String, NotFound> {
    Ok(if !name.is_empty() { name.to_owned() } else { return Err(NotFound::new(name.to_owned(), 2)) })
}

pub fn everything(path: &str, more: &str) -> Result<f64, EverythingError> {
    Ok(load_port(path)? as f64 + crn::parse_float(more)? * named(more)?.chars().count() as i64 as f64)
}

pub fn never() -> Result<(), ConfigError> {
    Err(ConfigError::new(String::new()))
}

pub fn whole(number: f64) -> i64 {
    (crn::int(crn::whole(number, 56)) + true as i64).at(56)
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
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

    /// The float in a text, which may have space around it, a sign, and `_` between digits.
    pub fn parse_float(text: &str) -> Result<f64, ParseError> {
        let word = strip(text);
        let number = match word.contains('_') {
            true => word.replace('_', "").parse().ok().filter(|_| are_between_digits(word)),
            false => word.parse().ok(),
        };
        number.ok_or_else(|| ParseError { message: format!("{text:?} is no float") })
    }

    /// Whether every `_` stands between two digits.
    fn are_between_digits(word: &str) -> bool {
        let letters = word.as_bytes();
        let is_digit = |at: usize| letters.get(at).is_some_and(u8::is_ascii_digit);
        let is_right = |at: usize| at > 0 && is_digit(at - 1) && is_digit(at + 1);
        (0..letters.len()).all(|at| letters[at] != b'_' || is_right(at))
    }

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

    /// The text of a file, with `\n` for every line end.
    pub fn read_text(path: &str) -> std::io::Result<String> {
        let text = std::fs::read_to_string(path)?;
        let bytes = text.as_bytes();
        if !bytes.contains(&b'\r') {
            return Ok(text);
        }

        let (mut out, mut at) = (String::with_capacity(text.len()), 0);
        while let Some(step) = bytes[at..].iter().position(|&b| b == b'\r') {
            let hit = at + step;
            out.push_str(&text[at..hit]);
            out.push('\n');
            at = hit + 1 + usize::from(bytes.get(hit + 1) == Some(&b'\n'));
        }
        out.push_str(&text[at..]);
        Ok(out)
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

    impl Repr for bool {
        fn write(&self, out: &mut String) {
            *out += bool_text(*self);
        }
    }

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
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

    /// Puts a list in the order of its keys. Items with equal keys stay as they were.
    pub fn sort_by_keys<T, K>(
        all: &mut Vec<T>,
        keys: Vec<K>,
        order: impl Fn(&K, &K) -> std::cmp::Ordering,
    ) {
        let mut pairs: Vec<(K, T)> = keys.into_iter().zip(all.drain(..)).collect();
        pairs.sort_by(|a, b| order(&a.0, &b.0));
        all.extend(pairs.into_iter().map(|pair| pair.1));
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

    /// A float without what is behind its point, or a stop that names the line.
    pub fn whole(number: f64, line: u32) -> i64 {
        let ends = -9223372036854775808.0..9223372036854775808.0;
        if !ends.contains(&number) {
            panic!("main.crn:{line}: {number} does not fit into int");
        }
        number as i64
    }

    /// Writes a file, which has only this text then.
    pub fn write_text(path: &str, text: &str) -> std::io::Result<()> {
        std::fs::write(path, text)
    }
}
