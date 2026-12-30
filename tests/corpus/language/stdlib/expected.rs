// Made by Carnelian from main.crn. Change that file, not this one.

pub fn doubled(one: &__crn_std::time::Duration) -> __crn_std::time::Duration {
    one.plus(one)
}

pub fn main() {
    let std = doubled(&__crn_std::time::milliseconds(1250));
    println!("{} {} {}", std.text(), crn::bool_text(std.equals(&__crn_std::time::Duration::new(2500000000))), __crn_std::encoding::url::percent_encode("a b"));
    let failed = 'tried1: {
        println!("{}", match __crn_std::encoding::url::percent_decode("a%20b") {
            Ok(value) => value,
            Err(error_) => break 'tried1 Some(error_),
        });
        println!("{}", match __crn_std::encoding::url::percent_decode("a%2") {
            Ok(value) => value,
            Err(error_) => break 'tried1 Some(error_),
        });
        None
    };
    if let Some(error) = failed {
        println!("wrong: {error}");
    }
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }
}

#[allow(dead_code, unused_imports)]
pub(crate) mod __crn_std {
pub mod encoding {
pub mod hex {
// Made by Carnelian from std/encoding/hex.crn. Change that file, not this one.

//! Bytes as text with two hexadecimal digits for each.

/// A text that is not made of pairs of hexadecimal digits.
#[derive(Debug)]
pub struct HexError {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl HexError {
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

impl std::fmt::Display for HexError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "HexError" } else { &self.message })
    }
}

impl std::error::Error for HexError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

/// The digits of these bytes, with small letters.
pub fn encode(data: &[u8]) -> String {
    crn::hex(data)
}

/// The digits of these bytes, with capital letters.
pub fn encode_upper(data: &[u8]) -> String {
    crn::hex(data).to_uppercase()
}

/// The bytes that the digits stand for, in small or capital letters.
pub fn decode(text: &str) -> Result<Vec<u8>, HexError> {
    let digits = text.as_bytes().to_vec();
    if (digits.len() as i64).rem_euclid(2) != 0 {
        return Err(HexError::new("the last digit stands alone".to_owned()));
    }
    let mut data: Vec<i64> = Vec::new();
    for at in crn::range(0, digits.len() as i64, 2, 25) {
        let high = digit(i64::from(*crn::item(&digits, at, 26)));
        let low = digit(i64::from(*crn::item(&digits, (crn::int(at) + 1).at(26), 26)));
        if high.is_none() || low.is_none() {
            return Err(HexError::new("this is no hexadecimal digit".to_owned()));
        }
        data.push((crn::int(high.unwrap()) * 16 + low.unwrap()).at(29));
    }
    Ok(crn::to_bytes(&data, 30))
}

/// The number that a digit stands for, which is given as a byte.
pub fn digit(letter: i64) -> Option<i64> {
    if 48 <= letter && letter <= 57 {
        return Some((crn::int(letter) - 48).at(36));
    }
    if 65 <= letter && letter <= 70 {
        return Some((crn::int(letter) - 55).at(38));
    }
    if 97 <= letter && letter <= 102 {
        return Some((crn::int(letter) - 87).at(40));
    }
    None
}

mod crn {
    /// Two digits for each byte.
    pub fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|one| format!("{one:02x}")).collect()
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
                Err(why) => panic!("std/encoding/hex.crn:{line}: {why}"),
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("std/encoding/hex.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }

    /// The ints from `from` up to `to`, or down to it, or a stop that names the line when the steps
    /// are 0.
    pub fn range(from: i64, to: i64, step: i64, line: u32) -> impl Iterator<Item = i64> {
        if step == 0 {
            panic!("std/encoding/hex.crn:{line}: with steps of 0 this never ends");
        }

        let all = std::iter::successors(Some(from), move |at| at.checked_add(step));
        all.take_while(move |at| if step > 0 { *at < to } else { *at > to })
    }

    /// A byte for each int, or a stop that names the line when one does not fit.
    pub fn to_bytes(numbers: &[i64], line: u32) -> Vec<u8> {
        let byte = |number: &i64| match u8::try_from(*number) {
            Ok(byte) => byte,
            Err(_) => panic!("std/encoding/hex.crn:{line}: {number} is no byte"),
        };
        numbers.iter().map(byte).collect()
    }
}
use super::super::super::__crn_std;
}
pub mod url {
// Made by Carnelian from std/encoding/url.crn. Change that file, not this one.

//! Text in URLs: percent signs of RFC 3986, and the pairs of a query.

const _DIGITS: &[u8] = b"0123456789ABCDEF";

const _PERCENT: i64 = 37;

/// A text in a URL with a broken percent sign, or one that is no UTF-8.
#[derive(Debug)]
pub struct UrlError {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl UrlError {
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

impl std::fmt::Display for UrlError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "UrlError" } else { &self.message })
    }
}

impl std::error::Error for UrlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

/// The text with a percent sign for all but letters, digits and `-._~`. A `/` gets one, too.
pub fn percent_encode(text: &str) -> String {
    let mut made: Vec<i64> = Vec::new();
    for byte in text.as_bytes().to_vec().iter().copied().map(i64::from) {
        if _stays(byte) {
            made.push(byte);
        } else {
            made.extend(vec![_PERCENT, i64::from(*crn::item(_DIGITS, (crn::int(byte) >> 4).at(21), 21)), i64::from(*crn::item(_DIGITS, byte & 15_i64, 21))]);
        }
    }
    crn::stop(crn::decode(&crn::to_bytes(&made, 22)), 22)
}

/// The text that was written with percent signs. A `+` stays one.
pub fn percent_decode(text: &str) -> Result<String, UrlError> {
    let letters = text.as_bytes().to_vec();
    let mut data: Vec<i64> = Vec::new();
    let mut at = 0;
    while at < letters.len() as i64 {
        if i64::from(*crn::item(&letters, at, 32)) != _PERCENT {
            data.push(i64::from(*crn::item(&letters, at, 33)));
            at = (crn::int(at) + 1).at(34);
            continue;
        }
        if (crn::int(at) + 2).at(37) >= letters.len() as i64 {
            return Err(UrlError::new("two digits belong behind a percent sign".to_owned()));
        }
        let high = __crn_std::encoding::hex::digit(i64::from(*crn::item(&letters, (crn::int(at) + 1).at(39), 39)));
        let low = __crn_std::encoding::hex::digit(i64::from(*crn::item(&letters, (crn::int(at) + 2).at(39), 39)));
        if high.is_none() || low.is_none() {
            return Err(UrlError::new("two digits belong behind a percent sign".to_owned()));
        }
        data.push((crn::int(high.unwrap()) * 16 + low.unwrap()).at(42));
        at = (crn::int(at) + 3).at(43);
    }
    crn::decode(&crn::to_bytes(&data, 45)).map_err(|cause| UrlError::new("this is no UTF-8".to_owned()).because(cause))
}

/// The names and values of a query, in their order. A `?` may stand before them, and a `+` is a space.
///
/// A name without a value has an empty one.
pub fn parse_query(query: &str) -> Result<Vec<(String, String)>, UrlError> {
    let mut query = query.to_owned();
    let mut pairs: Vec<(String, String)> = Vec::new();
    if query.starts_with("?") {
        query = crn::text_slice(&query, 1, i64::MAX).to_owned();
    }
    for &one in &crn::cut(&query, "&", 57) {
        if one != "" {
            let parts = crn::split(&one.replace("+", " "), "=", 59);
            let name = percent_decode(crn::item(&parts, 0, 60))?;
            let value = percent_decode(&crn::slice(&parts, 1, i64::MAX).join("="))?;
            pairs.push((name, value));
        }
    }
    Ok(pairs)
}

/// The query for names and values, with `%20` for a space.
pub fn encode_query(pairs: &[(String, String)]) -> String {
    let mut joined = String::new();
    let mut first = true;
    for (name, value) in pairs {
        if !first {
            joined.push_str("&");
        }
        first = false;
        joined.push_str(&format!("{}={}", percent_encode(name), percent_encode(value)));
    }
    joined
}

/// Whether a byte needs no percent sign.
fn _stays(byte: i64) -> bool {
    let is_letter = 65 <= byte && byte <= 90 || 97 <= byte && byte <= 122;
    is_letter || 48 <= byte && byte <= 57 || [45, 46, 95, 126].contains(&byte)
}

mod crn {
    /// What stands between every `between`, or a stop that names the line when that is empty.
    pub fn cut<'a>(text: &'a str, between: &str, line: u32) -> Vec<&'a str> {
        if between.is_empty() {
            panic!("std/encoding/url.crn:{line}: there is nothing to split at");
        }
        text.split(between).collect()
    }

    /// The text that these bytes are in UTF-8.
    pub fn decode(bytes: &[u8]) -> Result<String, ParseError> {
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(text.to_owned()),
            Err(why) => Err(ParseError { message: format!("these bytes are no text: {why}") }),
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
                Err(why) => panic!("std/encoding/url.crn:{line}: {why}"),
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("std/encoding/url.crn:{line}: there is no item {at} in a list of {}", all.len()),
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

    /// `a << b`, if it fits.
    fn left(a: i64, b: i64) -> Result<i64, &'static str> {
        if b < 0 {
            return Err("a negative number of steps");
        }
        let factor = u32::try_from(b).ok().and_then(|b| 1i64.checked_shl(b)).filter(|one| *one > 0);
        match (a, factor) {
            (0, _) => Ok(0),
            (_, Some(factor)) => a.checked_mul(factor).ok_or(TOO_LARGE),
            (_, None) => Err(TOO_LARGE),
        }
    }

    /// `a >> b`.
    fn right(a: i64, b: i64) -> Result<i64, &'static str> {
        match b {
            ..=-1 => Err("a negative number of steps"),
            _ => Ok(a >> b.min(63)),
        }
    }

    steps! {
        BitOr bitor |a: i64, b| Ok(a | b);
        BitAnd bitand |a: i64, b| Ok(a & b);
        BitXor bitxor |a: i64, b| Ok(a ^ b);
        Shl shl left;
        Shr shr right;
    }

    /// The items from `from` up to `to`, each counted from the end when it is negative.
    pub fn slice<T>(all: &[T], from: i64, to: i64) -> &[T] {
        let len = all.len() as i64;
        let place = |at: i64| {
            let at = if at < 0 { at + len } else { at };
            at.clamp(0, len) as usize
        };

        all.get(place(from)..place(to)).unwrap_or(&[])
    }

    /// The parts between every `between`, or a stop that names the line when that is empty.
    pub fn split(text: &str, between: &str, line: u32) -> Vec<String> {
        if between.is_empty() {
            panic!("std/encoding/url.crn:{line}: there is nothing to split at");
        }
        text.split(between).map(String::from).collect()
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
        panic!("std/encoding/url.crn:{line}: {said}")
    }

    /// The characters from `from` up to `to`, counted from the end when negative.
    pub fn text_slice(text: &str, from: i64, to: i64) -> &str {
        if from >= 0 && to >= 0 {
            return text_slice_forward(text, from, to);
        }
        if text.is_ascii() {
            let count = text.len() as i64;
            let start = (if from < 0 { from + count } else { from }).clamp(0, count) as usize;
            let end = (if to < 0 { to + count } else { to }).clamp(0, count) as usize;
            return if start >= end { "" } else { &text[start..end] };
        }

        let count = text.chars().count() as i64;
        let start = (if from < 0 { from + count } else { from }).clamp(0, count) as usize;
        let end = (if to < 0 { to + count } else { to }).clamp(0, count) as usize;
        if start >= end {
            return "";
        }

        let mut iter = text.char_indices();
        let Some((first, _)) = iter.nth(start) else {
            return "";
        };
        let last = iter.nth(end - start - 1).map_or(text.len(), |(byte, _)| byte);
        &text[first..last]
    }

    /// Slices `text[from:to]` when both bounds are non-negative, without counting the whole string.
    fn text_slice_forward(text: &str, from: i64, to: i64) -> &str {
        let Ok(start) = usize::try_from(from) else {
            return "";
        };
        if from >= to || start >= text.len() {
            return "";
        }

        if to == i64::MAX && text.as_bytes()[..start].is_ascii() {
            return &text[start..];
        }
        let end = usize::try_from(to).map_or(text.len(), |to| to.min(text.len()));
        if text.as_bytes()[..end].is_ascii() {
            return &text[start..end];
        }

        let mut iter = text.char_indices();
        let Some((first, _)) = iter.nth(start) else {
            return "";
        };
        if to == i64::MAX {
            return &text[first..];
        }
        let last = usize::try_from(to - from - 1)
            .ok()
            .and_then(|step| iter.nth(step))
            .map_or(text.len(), |(byte, _)| byte);
        &text[first..last]
    }

    /// A byte for each int, or a stop that names the line when one does not fit.
    pub fn to_bytes(numbers: &[i64], line: u32) -> Vec<u8> {
        let byte = |number: &i64| match u8::try_from(*number) {
            Ok(byte) => byte,
            Err(_) => panic!("std/encoding/url.crn:{line}: {number} is no byte"),
        };
        numbers.iter().map(byte).collect()
    }
}
use super::super::super::__crn_std;
}
}
pub mod time {
// Made by Carnelian from std/time.crn. Change that file, not this one.

//! Clocks, spans of time, and waiting.

/// A span of time in nanoseconds, which is never negative.
#[derive(Clone, Debug)]
pub struct Duration {
    _nanos: i64,
}

impl Duration {
    /// A span of this many nanoseconds. A negative number stops the program.
    pub fn new(nanos: i64) -> Self {
        assert!(nanos >= 0, "std/time.crn:11: a duration is never negative");
        let _nanos = nanos;
        Self { _nanos }
    }

    /// The whole seconds.
    pub fn whole_seconds(&self) -> i64 {
        self._nanos.div_euclid(1000000000)
    }

    /// The seconds with their fraction.
    pub fn total_seconds(&self) -> f64 {
        crn::divide_ints(self._nanos, 1000000000, 20)
    }

    /// The whole milliseconds.
    pub fn whole_milliseconds(&self) -> i64 {
        self._nanos.div_euclid(1000000)
    }

    /// The whole microseconds.
    pub fn whole_microseconds(&self) -> i64 {
        self._nanos.div_euclid(1000)
    }

    /// The nanoseconds.
    pub fn whole_nanoseconds(&self) -> i64 {
        self._nanos
    }

    /// Whether no time is in it.
    pub fn is_zero(&self) -> bool {
        self._nanos == 0
    }

    /// What is left without `other`, or a zero duration when that is longer.
    pub fn saturating_sub(&self, other: &Duration) -> Duration {
        Duration::new((crn::int(self._nanos) - other._nanos).at(40).max(0))
    }

    /// Both, one behind the other.
    pub fn plus(&self, other: &Duration) -> Duration {
        Duration::new((crn::int(self._nanos) + other._nanos).at(44))
    }

    /// What is left without `other`. A longer one stops the program.
    pub fn minus(&self, other: &Duration) -> Duration {
        Duration::new((crn::int(self._nanos) - other._nanos).at(48))
    }

    /// Whether it is the shorter one.
    pub fn is_less(&self, other: &Duration) -> bool {
        self._nanos < other._nanos
    }

    /// Whether it is at most as long.
    pub fn is_at_most(&self, other: &Duration) -> bool {
        self._nanos <= other._nanos
    }

    /// Whether both are as long.
    pub fn equals(&self, other: &Duration) -> bool {
        self._nanos == other._nanos
    }

    /// The hash of the duration in nanoseconds.
    pub fn hashed(&self) -> i64 {
        crn::hash(&self._nanos)
    }

    /// The time in the largest unit that fits, as in `1.5ms`.
    pub fn text(&self) -> String {
        if self._nanos >= 1000000000 {
            return _written(crn::divide_ints(self._nanos, 1000000000, 69), "s");
        }
        if self._nanos >= 1000000 {
            return _written(crn::divide_ints(self._nanos, 1000000, 71), "ms");
        }
        if self._nanos >= 1000 {
            return _written(crn::divide_ints(self._nanos, 1000, 73), "us");
        }
        format!("{}ns", self._nanos)
    }

    /// The time as it appears in a list.
    pub fn repr(&self) -> String {
        self.text()
    }
}

impl PartialEq for Duration {
    fn eq(&self, other: &Self) -> bool {
        self.equals(other)
    }
}

impl Eq for Duration {}

impl std::hash::Hash for Duration {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i64(self.hashed());
    }
}

impl PartialOrd for Duration {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(match (self.is_less(other), other.is_less(self)) {
            (true, _) => std::cmp::Ordering::Less,
            (_, true) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        })
    }

    fn lt(&self, other: &Self) -> bool {
        self.is_less(other)
    }

    fn gt(&self, other: &Self) -> bool {
        other.is_less(self)
    }

    fn le(&self, other: &Self) -> bool {
        self.is_at_most(other)
    }

    fn ge(&self, other: &Self) -> bool {
        other.is_at_most(self)
    }
}

impl std::fmt::Display for Duration {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.text())
    }
}

/// A moment on a clock that only goes forward. It has no date.
#[derive(Clone, Debug)]
pub struct Instant {
    _nanos: i64,
}

impl Instant {
    /// The moment when it is made.
    pub fn new() -> Self {
        Self { _nanos: _nanos_now() }
    }

    /// The time since then.
    pub fn elapsed(&self) -> Duration {
        Instant::new().duration_since(self)
    }

    /// The time from an earlier moment to this one, or a zero duration when that is the later one.
    pub fn duration_since(&self, earlier: &Instant) -> Duration {
        Duration::new((crn::int(self._nanos) - earlier._nanos).at(135).max(0))
    }

    /// Whether it is the earlier one.
    pub fn is_less(&self, other: &Instant) -> bool {
        self._nanos < other._nanos
    }

    /// Whether it is no later than another.
    pub fn is_at_most(&self, other: &Instant) -> bool {
        self._nanos <= other._nanos
    }

    /// Whether both are the same moment.
    pub fn equals(&self, other: &Instant) -> bool {
        self._nanos == other._nanos
    }

    /// The hash of the instant's clock reading.
    pub fn hashed(&self) -> i64 {
        crn::hash(&self._nanos)
    }
}

impl PartialEq for Instant {
    fn eq(&self, other: &Self) -> bool {
        self.equals(other)
    }
}

impl Eq for Instant {}

impl std::hash::Hash for Instant {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i64(self.hashed());
    }
}

impl PartialOrd for Instant {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(match (self.is_less(other), other.is_less(self)) {
            (true, _) => std::cmp::Ordering::Less,
            (_, true) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        })
    }

    fn lt(&self, other: &Self) -> bool {
        self.is_less(other)
    }

    fn gt(&self, other: &Self) -> bool {
        other.is_less(self)
    }

    fn le(&self, other: &Self) -> bool {
        self.is_at_most(other)
    }

    fn ge(&self, other: &Self) -> bool {
        other.is_at_most(self)
    }
}

/// A number with at most three decimals, and its unit.
fn _written(value: f64, unit: &str) -> String {
    let mut text = format!("{}", crn::fixed(value, 3));
    while text.ends_with("0") {
        text = crn::text_slice(&text, 0, -1).to_owned();
    }
    format!("{}{unit}", crn::remove_suffix(&text, "."))
}

/// A non-negative number of seconds, rounded to the nearest nanosecond.
pub fn seconds(value: f64) -> Duration {
    assert!(value >= 0.0, "std/time.crn:91: a duration is never negative");
    let whole = crn::whole(value, 92);
    let fraction = crn::round((value - whole as f64) * 1000000000.0, 93);
    Duration::new((crn::int(whole) * 1000000000 + fraction).at(94))
}

/// A span of whole milliseconds.
pub fn milliseconds(value: i64) -> Duration {
    Duration::new((crn::int(value) * 1000000).at(99))
}

/// A span of whole microseconds.
pub fn microseconds(value: i64) -> Duration {
    Duration::new((crn::int(value) * 1000).at(104))
}

/// A span of nanoseconds.
pub fn nanoseconds(value: i64) -> Duration {
    Duration::new(value)
}

/// The nanoseconds since this was asked for the first time, on a clock that nobody sets.
fn _nanos_now() -> i64 {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let origin = ORIGIN.get_or_init(std::time::Instant::now);
    i64::try_from(origin.elapsed().as_nanos()).unwrap_or(i64::MAX)
}

/// Waits for seconds with a fraction. A negative number stops the program.
pub fn sleep(value: f64) {
    sleep_duration(&seconds(value));
}

/// Waits for a span of time.
pub fn sleep_duration(duration: &Duration) {
    std::thread::sleep(std::time::Duration::from_nanos(duration.whole_nanoseconds().unsigned_abs()));
}

/// The nanoseconds since the beginning of 1970 in UTC. A clock that is set to before that gives less than 0.
fn _unix_nanos() -> i64 {
    let whole = |time: std::time::Duration| i64::try_from(time.as_nanos()).unwrap_or(i64::MAX);
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(since) => whole(since),
        Err(error) => -whole(error.duration()),
    }
}

/// The whole seconds since the beginning of 1970 in UTC.
pub fn unix_timestamp() -> i64 {
    _unix_nanos().div_euclid(1000000000)
}

/// The whole milliseconds since the beginning of 1970 in UTC.
pub fn unix_timestamp_millis() -> i64 {
    _unix_nanos().div_euclid(1000000)
}

/// The seconds since the beginning of 1970 in UTC with their fraction, as `time.time()` of Python.
pub fn unix_timestamp_float() -> f64 {
    crn::divide_ints(_unix_nanos(), 1000000000, 187)
}

mod crn {
    /// The float that is nearest to `a / b`, or a stop that names the line when `b` is 0.
    pub fn divide_ints(a: i64, b: i64, line: u32) -> f64 {
        if b == 0 {
            panic!("std/time.crn:{line}: division by zero");
        }

        // Up to here every int is a float.
        let end = 1 << 53;
        if a.unsigned_abs() <= end && b.unsigned_abs() <= end {
            return a as f64 / b as f64;
        }

        // As many digits as there are, with a last one that says whether more would follow.
        let (above, below) = (a.unsigned_abs() as u128, b.unsigned_abs() as u128);
        let shift = above.leading_zeros().min(127);
        let above = above << shift;
        let digits = above / below | u128::from(above % below != 0);

        let size = digits as f64 * f64::from_bits(u64::from(1023 - shift) << 52);
        if (a < 0) == (b < 0) { size } else { -size }
    }

    /// What has a number that is the same for all that is equal to it.
    pub trait Hashed {
        /// The number. That of an int is the one of Python.
        fn hashed(&self) -> i64;
    }

    impl Hashed for i64 {
        fn hashed(&self) -> i64 {
            match *self % ((1 << 61) - 1) {
                -1 => -2,
                number => number,
            }
        }
    }

    impl Hashed for bool {
        fn hashed(&self) -> i64 {
            i64::from(*self)
        }
    }

    impl Hashed for [u8] {
        fn hashed(&self) -> i64 {
            let mut state = std::hash::DefaultHasher::new();
            std::hash::Hash::hash(self, &mut state);
            std::hash::Hasher::finish(&state) as i64
        }
    }

    impl Hashed for str {
        fn hashed(&self) -> i64 {
            self.as_bytes().hashed()
        }
    }

    /// The number of a value.
    pub fn hash<T: Hashed + ?Sized>(value: &T) -> i64 {
        value.hashed()
    }

    /// A float formatted with a fixed number of digits behind the point.
    pub struct Fixed(f64, usize);

    impl std::fmt::Display for Fixed {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            if self.0.is_nan() {
                return out.pad("nan");
            }
            if out.width().is_none() {
                return write!(out, "{:.*}", self.1, self.0);
            }
            out.pad(&format!("{:.*}", self.1, self.0))
        }
    }

    /// A float with this many digits behind the point.
    pub fn fixed(number: f64, digits: usize) -> Fixed {
        Fixed(number, digits)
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
                Err(why) => panic!("std/time.crn:{line}: {why}"),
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

    /// The text without a trailing suffix, once.
    pub fn remove_suffix<'a>(text: &'a str, suffix: &str) -> &'a str {
        text.strip_suffix(suffix).unwrap_or(text)
    }

    /// The nearest int, the even one of two, or a stop that names the line when it does not fit.
    pub fn round(number: f64, line: u32) -> i64 {
        let ends = -9223372036854775808.0..9223372036854775808.0;
        if !ends.contains(&number) {
            panic!("std/time.crn:{line}: {number} does not fit into int");
        }
        number.round_ties_even() as i64
    }

    /// The characters from `from` up to `to`, counted from the end when negative.
    pub fn text_slice(text: &str, from: i64, to: i64) -> &str {
        if from >= 0 && to >= 0 {
            return text_slice_forward(text, from, to);
        }
        if text.is_ascii() {
            let count = text.len() as i64;
            let start = (if from < 0 { from + count } else { from }).clamp(0, count) as usize;
            let end = (if to < 0 { to + count } else { to }).clamp(0, count) as usize;
            return if start >= end { "" } else { &text[start..end] };
        }

        let count = text.chars().count() as i64;
        let start = (if from < 0 { from + count } else { from }).clamp(0, count) as usize;
        let end = (if to < 0 { to + count } else { to }).clamp(0, count) as usize;
        if start >= end {
            return "";
        }

        let mut iter = text.char_indices();
        let Some((first, _)) = iter.nth(start) else {
            return "";
        };
        let last = iter.nth(end - start - 1).map_or(text.len(), |(byte, _)| byte);
        &text[first..last]
    }

    /// Slices `text[from:to]` when both bounds are non-negative, without counting the whole string.
    fn text_slice_forward(text: &str, from: i64, to: i64) -> &str {
        let Ok(start) = usize::try_from(from) else {
            return "";
        };
        if from >= to || start >= text.len() {
            return "";
        }

        if to == i64::MAX && text.as_bytes()[..start].is_ascii() {
            return &text[start..];
        }
        let end = usize::try_from(to).map_or(text.len(), |to| to.min(text.len()));
        if text.as_bytes()[..end].is_ascii() {
            return &text[start..end];
        }

        let mut iter = text.char_indices();
        let Some((first, _)) = iter.nth(start) else {
            return "";
        };
        if to == i64::MAX {
            return &text[first..];
        }
        let last = usize::try_from(to - from - 1)
            .ok()
            .and_then(|step| iter.nth(step))
            .map_or(text.len(), |(byte, _)| byte);
        &text[first..last]
    }

    /// A float without what is behind its point, or a stop that names the line.
    pub fn whole(number: f64, line: u32) -> i64 {
        let ends = -9223372036854775808.0..9223372036854775808.0;
        if !ends.contains(&number) {
            panic!("std/time.crn:{line}: {number} does not fit into int");
        }
        number as i64
    }
}
use super::super::__crn_std;
}
}
