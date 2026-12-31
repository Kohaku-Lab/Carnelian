// Made by Carnelian from main.crn. Change that file, not this one.

pub use crn::ParseError;

#[derive(Clone, Debug)]
pub struct ConfigError {
    pub message: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl ConfigError {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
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

#[derive(Clone, Debug)]
pub struct NotFound {
    pub name: String,
    pub tried: i64,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl NotFound {
    pub fn new(name: String, tried: i64) -> Self {
        Self { name, tried, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
        self
    }
}

impl std::fmt::Display for NotFound {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "NotFound(name={}, tried={:?})", crn::repr(&self.name), self.tried)
    }
}

impl std::error::Error for NotFound {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Clone, Debug)]
pub struct BadCode {
    pub code: i64,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl BadCode {
    pub fn new(code: i64) -> Self {
        Self { code, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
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

#[derive(Clone, Debug)]
pub struct BadFlag {
    pub code: i64,
    pub ok: bool,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl BadFlag {
    pub fn new(code: i64, ok: bool) -> Self {
        Self { code, ok, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
        self
    }
}

impl std::fmt::Display for BadFlag {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "BadFlag(code={:?}, ok={})", self.code, crn::repr(&self.ok))
    }
}

impl std::error::Error for BadFlag {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Debug)]
pub enum LoadPortError {
    ConfigError(ConfigError),
    ParseError(crn::ParseError),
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

impl From<crn::ParseError> for LoadPortError {
    fn from(error: crn::ParseError) -> Self {
        LoadPortError::ParseError(error)
    }
}

#[derive(Debug)]
pub enum EverythingError {
    NotFound(NotFound),
    ParseError(crn::ParseError),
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

impl From<crn::ParseError> for EverythingError {
    fn from(error: crn::ParseError) -> Self {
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
    let text: String = crn::read_text(path).map_err(|error| ConfigError::new("cannot read the config".to_owned()).because(error))?;
    Ok(crn::parse_int(crn::strip(&text))?)
}

pub fn port_or_stop(path: &str) -> i64 {
    crn::stop(load_port(path), 25)
}

pub fn save(path: &str, text: &str) -> Result<(), std::io::Error> {
    let _value = crn::write_text(path, text)?;
    Ok(())
}

pub fn numbers(texts: &[String]) -> Result<Vec<i64>, crn::ParseError> {
    let mut items: Vec<i64> = Vec::new();
    for text in texts.iter().map(String::as_str) {
        items.push((crn::int(crn::parse_int(text)?) * 2_i64).at(33));
    }
    Ok(items)
}

pub fn by_number(texts: &[String]) -> Result<Vec<String>, crn::ParseError> {
    let mut own: Vec<String> = texts.to_vec();
    let keys: Vec<i64> = own.iter().map(|text| crn::parse_int(text)).collect::<Result<_, _>>()?;
    crn::sort_by_keys(&mut own, keys, |a, b| crn::order_any(b, a, 38));
    Ok(own)
}

pub fn named(name: &str) -> Result<String, NotFound> {
    let holds: bool = !name.is_empty();
    let text: &str;
    if holds {
        text = name;
    } else {
        return Err(NotFound::new(name.to_owned(), 2_i64));
    }
    Ok(text.to_owned())
}

pub fn everything(path: &str, more: &str) -> Result<f64, EverythingError> {
    Ok((load_port(path)? as f64) + (crn::parse_float(more)? * ((named(more)?.chars().count() as i64) as f64)))
}

pub fn never() -> Result<(), ConfigError> {
    Err(ConfigError::new("".to_owned()))
}

pub fn whole(number: f64) -> i64 {
    (crn::int(crn::whole(number, 56)) + i64::from(true)).at(56)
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

    /// Compares two values, of which neither may be NaN.
    pub fn order_any<T: PartialOrd + ?Sized>(left: &T, right: &T, line: u32) -> std::cmp::Ordering {
        match left.partial_cmp(right) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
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
