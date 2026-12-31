// Made by Carnelian from main.crn. Change that file, not this one.

pub fn doubled(one: &__crn_std::time::DurationRef) -> __crn_std::time::DurationRef {
    one.plus(one)
}

pub fn main() {
    let std: __crn_std::time::DurationRef = doubled(&__crn_std::time::milliseconds(1250_i64));
    println!("{} {} {}", std.text(), crn::bool_text(std.equals(&__crn_std::time::DurationRef::new(2500000000_i64))), __crn_std::encoding::url::percent_encode("a b"));
    'done1: {
        enum Failed1 {
            UrlError(__crn_std::encoding::url::UrlError),
        }
        let failed: Failed1 = 'tried1: {
            let result = __crn_std::encoding::url::percent_decode("a%20b");
            let percent_decode = match result {
                Ok(value) => value,
                Err(error) => {
                    break 'tried1 Failed1::UrlError(error);
                }
            };
            println!("{}", percent_decode.as_str());
            let result = __crn_std::encoding::url::percent_decode("a%2");
            let percent_decode = match result {
                Ok(value) => value,
                Err(error) => {
                    break 'tried1 Failed1::UrlError(error);
                }
            };
            println!("{}", percent_decode.as_str());
            break 'done1;
        };
        match failed {
            Failed1::UrlError(error) => {
                println!("wrong: {}", (&error).to_string());
            }
        }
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
#[derive(Clone, Debug)]
pub struct HexError {
    pub message: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl HexError {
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
    let digits: Vec<u8> = text.as_bytes().to_vec();
    if (crn::int(digits.len() as i64) % 2_i64).at(21) != 0 {
        return Err(HexError::new("the last digit stands alone".to_owned()));
    }
    let mut data: Vec<i64> = Vec::new();
    for at in crn::range(0_i64, digits.len() as i64, 2_i64, 25) {
        let high: Option<i64> = digit(i64::from(*crn::item(&digits, at, 26)));
        let low: Option<i64> = digit(i64::from(*crn::item(&digits, (crn::int(at) + 1_i64).at(26), 26)));
        if high.is_none() || low.is_none() {
            return Err(HexError::new("this is no hexadecimal digit".to_owned()));
        }
        let high: i64 = high.unwrap_or_else(|| crn::nothing(29));
        let value: i64 = (crn::int(high) * 16_i64).at(29);
        let low: i64 = low.unwrap_or_else(|| crn::nothing(29));
        data.push((crn::int(value) + low).at(29));
    }
    Ok(crn::to_bytes(&data, 30))
}

/// The number that a digit stands for, which is given as a byte.
pub fn digit(letter: i64) -> Option<i64> {
    if 48 <= letter && letter <= 57 {
        return Some((crn::int(letter) - 48_i64).at(36));
    }
    if 65 <= letter && letter <= 70 {
        return Some((crn::int(letter) - 55_i64).at(38));
    }
    if 97 <= letter && letter <= 102 {
        return Some((crn::int(letter) - 87_i64).at(40));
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

    /// `a / b`, rounded down.
    fn whole_part(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let whole = a.checked_div(b).ok_or(TOO_LARGE)?;
        Ok(if a % b != 0 && (a < 0) != (b < 0) { whole - 1 } else { whole })
    }

    /// What is left of `a` after that, which has the sign of `b`.
    fn rest(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let rest = a.wrapping_rem(b);
        Ok(if rest != 0 && (rest < 0) != (b < 0) { rest + b } else { rest })
    }

    steps! {
        Div div whole_part;
        Rem rem rest;
    }

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("std/encoding/hex.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("std/encoding/hex.crn:{line}: there is nothing here")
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
#[derive(Clone, Debug)]
pub struct UrlError {
    pub message: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl UrlError {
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
    for byte in text.bytes().map(i64::from) {
        if _stays(byte) {
            made.push(byte);
        } else {
            made.extend_from_slice(&vec![_PERCENT, i64::from(*crn::item(&_DIGITS.to_vec(), (crn::int(byte) >> 4_i64).at(21), 21)), i64::from(*crn::item(&_DIGITS.to_vec(), (crn::int(byte) & 15_i64).at(21), 21))].to_vec());
        }
    }
    crn::stop(crn::decode(&crn::to_bytes(&made, 22)), 22)
}

/// The text that was written with percent signs. A `+` stays one.
pub fn percent_decode(text: &str) -> Result<String, UrlError> {
    let letters: Vec<u8> = text.as_bytes().to_vec();
    let mut data: Vec<i64> = Vec::new();
    let mut at: i64 = 0;
    while at < (letters.len() as i64) {
        if i64::from(*crn::item(&letters, at, 32)) != _PERCENT {
            data.push(i64::from(*crn::item(&letters, at, 33)));
            at = (crn::int(at) + 1_i64).at(34);
            continue;
        }
        if (crn::int(at) + 2_i64).at(37) >= (letters.len() as i64) {
            return Err(UrlError::new("two digits belong behind a percent sign".to_owned()));
        }
        let high: Option<i64> = __crn_std::encoding::hex::digit(i64::from(*crn::item(&letters, (crn::int(at) + 1_i64).at(39), 39)));
        let low: Option<i64> = __crn_std::encoding::hex::digit(i64::from(*crn::item(&letters, (crn::int(at) + 2_i64).at(39), 39)));
        if high.is_none() || low.is_none() {
            return Err(UrlError::new("two digits belong behind a percent sign".to_owned()));
        }
        let high: i64 = high.unwrap_or_else(|| crn::nothing(42));
        let value: i64 = (crn::int(high) * 16_i64).at(42);
        let low: i64 = low.unwrap_or_else(|| crn::nothing(42));
        data.push((crn::int(value) + low).at(42));
        at = (crn::int(at) + 3_i64).at(43);
    }
    crn::decode(&crn::to_bytes(&data, 45)).map_err(|error| UrlError::new("this is no UTF-8".to_owned()).because(error))
}

/// The names and values of a query, in their order. A `?` may stand before them, and a `+` is a space.
///
/// A name without a value has an empty one.
pub fn parse_query(query: &str) -> Result<crn::Shared<Vec<(String, String)>>, UrlError> {
    let mut query: String = query.to_owned();
    let mut pairs: Vec<(String, String)> = Vec::new();
    if query.starts_with("?") {
        query = crn::slice(&query.chars().map(String::from).collect::<Vec<_>>(), 1, i64::MAX).to_vec().join("");
    }
    for one in crn::split_n(&query, Some("&".to_owned()).as_deref(), -1, false, 57).iter().map(String::as_str) {
        if one != "" {
            let parts: Vec<String> = crn::split_n(&one.replace("+", " "), Some("=".to_owned()).as_deref(), -1, false, 59);
            let name: String = percent_decode(crn::item(&parts, 0, 60))?;
            let value: String = percent_decode(&crn::slice(&parts, 1, i64::MAX).to_vec().join("="))?;
            pairs.push((name, value));
        }
    }
    Ok(crn::shared(pairs))
}

/// The query for names and values, with `%20` for a space.
pub fn encode_query(pairs: &crn::Shared<Vec<(String, String)>>) -> String {
    crn::join_text(pairs.borrow().iter().map(|other_value| {
        let name: &str = other_value.0.as_str();
        let value: &str = other_value.1.as_str();
        format!("{}={}", percent_encode(name).as_str().to_string().as_str(), percent_encode(value).as_str())
    }), "&")
}

/// Whether a byte needs no percent sign.
fn _stays(byte: i64) -> bool {
    let holds: bool = 65 <= byte && byte <= 90;
    let is_letter: bool = holds || ({
        let holds: bool = 97 <= byte && byte <= 122;
        holds
    });
    let holds: bool = is_letter || ({
        let holds: bool = 48 <= byte && byte <= 57;
        holds
    });
    return holds || [45, 46, 95, 126].contains(&byte);
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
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

    /// Joins each piece to the preceding ones with the separator in between.
    pub fn join_text(parts: impl IntoIterator<Item = impl AsRef<str>>, separator: &str) -> String {
        let mut out = String::new();
        for (at, part) in parts.into_iter().enumerate() {
            if at != 0 {
                out.push_str(separator);
            }
            out.push_str(part.as_ref());
        }
        out
    }

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("std/encoding/url.crn:{line}: there is nothing here")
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
        i64::try_from(i128::from(a) << b.min(64)).map_err(|_| TOO_LARGE)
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

    /// Splits `text` at `between` (or whitespace when `None`), at most `max` times.
    pub fn split_n(
        text: &str,
        between: Option<&str>,
        max: i64,
        from_right: bool,
        line: u32,
    ) -> Vec<String> {
        let Some(sep) = between else {
            return split_space_n(text, max, from_right);
        };

        if sep.is_empty() {
            panic!("std/encoding/url.crn:{line}: there is nothing to split at");
        }

        let limit = usize::try_from(max).map_or(usize::MAX, |max| max.saturating_add(1));
        if !from_right {
            return text.splitn(limit, sep).map(String::from).collect();
        }
        let mut out: Vec<String> = text.rsplitn(limit, sep).map(String::from).collect();
        out.reverse();
        out
    }

    /// Splits `text` on runs of whitespace from either side, at most `max` times.
    fn split_space_n(text: &str, max: i64, from_right: bool) -> Vec<String> {
        if max < 0 {
            return words(text).into_iter().map(String::from).collect();
        }

        let is_space = |one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one);
        let mut out = Vec::new();
        let mut left = if from_right {
            text.trim_end_matches(is_space)
        } else {
            text.trim_start_matches(is_space)
        };

        for _ in 0..max {
            let found = if from_right { left.rfind(is_space) } else { left.find(is_space) };
            let Some(at) = found else { break };

            if from_right {
                let len = left[at..].chars().next().map_or(1, char::len_utf8);
                out.push(left[at + len..].to_owned());
                left = left[..at].trim_end_matches(is_space);
            } else {
                out.push(left[..at].to_owned());
                left = left[at..].trim_start_matches(is_space);
            }
        }

        if !left.is_empty() {
            out.push(left.to_owned());
        }
        if from_right {
            out.reverse();
        }
        out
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

    /// A byte for each int, or a stop that names the line when one does not fit.
    pub fn to_bytes(numbers: &[i64], line: u32) -> Vec<u8> {
        let byte = |number: &i64| match u8::try_from(*number) {
            Ok(byte) => byte,
            Err(_) => panic!("std/encoding/url.crn:{line}: {number} is no byte"),
        };
        numbers.iter().map(byte).collect()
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

pub type DurationRef = crn::Ref<Duration>;

impl Duration {
    /// A span of this many nanoseconds. A negative number stops the program.
    pub fn new(nanos: i64) -> Self {
        if !(nanos >= 0) {
            let text: &str = "a duration is never negative";
            panic!("std/time.crn:11: {}", text);
        }
        let _nanos: i64 = nanos;
        Duration { _nanos }
    }
}

impl DurationRef {
    pub fn new(nanos: i64) -> Self {
        Duration::new(nanos).into()
    }

    /// The whole seconds.
    pub fn whole_seconds(&self) -> i64 {
        (crn::int(self.borrow()._nanos) / 1000000000_i64).at(16)
    }

    /// The seconds with their fraction.
    pub fn total_seconds(&self) -> f64 {
        crn::divide_ints(self.borrow()._nanos, 1000000000_i64, 20)
    }

    /// The whole milliseconds.
    pub fn whole_milliseconds(&self) -> i64 {
        (crn::int(self.borrow()._nanos) / 1000000_i64).at(24)
    }

    /// The whole microseconds.
    pub fn whole_microseconds(&self) -> i64 {
        (crn::int(self.borrow()._nanos) / 1000_i64).at(28)
    }

    /// The nanoseconds.
    pub fn whole_nanoseconds(&self) -> i64 {
        self.borrow()._nanos
    }

    /// Whether no time is in it.
    pub fn is_zero(&self) -> bool {
        self.borrow()._nanos == 0
    }

    /// What is left without `other`, or a zero duration when that is longer.
    pub fn saturating_sub(&self, other: &DurationRef) -> DurationRef {
        let value: i64 = self.borrow()._nanos;
        let other_value: i64 = other.borrow()._nanos;
        DurationRef::from(Duration::new(crn::first(&[(crn::int(value) - other_value).at(40), 0], 40, |a, b| crn::order_any(b, a, 40)).clone()))
    }

    /// Both, one behind the other.
    pub fn plus(&self, other: &DurationRef) -> DurationRef {
        let value: i64 = self.borrow()._nanos;
        let other_value: i64 = other.borrow()._nanos;
        DurationRef::from(Duration::new((crn::int(value) + other_value).at(44)))
    }

    /// What is left without `other`. A longer one stops the program.
    pub fn minus(&self, other: &DurationRef) -> DurationRef {
        let value: i64 = self.borrow()._nanos;
        let other_value: i64 = other.borrow()._nanos;
        DurationRef::from(Duration::new((crn::int(value) - other_value).at(48)))
    }

    /// Whether it is the shorter one.
    pub fn is_less(&self, other: &DurationRef) -> bool {
        self.borrow()._nanos < other.borrow()._nanos
    }

    /// Whether it is at most as long.
    pub fn is_at_most(&self, other: &DurationRef) -> bool {
        self.borrow()._nanos <= other.borrow()._nanos
    }

    /// Whether both are as long.
    pub fn equals(&self, other: &DurationRef) -> bool {
        self.borrow()._nanos == other.borrow()._nanos
    }

    /// The hash of the duration in nanoseconds.
    pub fn hashed(&self) -> i64 {
        crn::hash(&self.borrow()._nanos)
    }

    /// The time in the largest unit that fits, as in `1.5ms`.
    pub fn text(&self) -> String {
        if self.borrow()._nanos >= 1000000000 {
            return _written(crn::divide_ints(self.borrow()._nanos, 1000000000_i64, 69), "s");
        }
        if self.borrow()._nanos >= 1000000 {
            return _written(crn::divide_ints(self.borrow()._nanos, 1000000_i64, 71), "ms");
        }
        if self.borrow()._nanos >= 1000 {
            return _written(crn::divide_ints(self.borrow()._nanos, 1000_i64, 73), "us");
        }
        format!("{}ns", self.borrow()._nanos)
    }

    /// The time as it appears in a list.
    pub fn repr(&self) -> String {
        self.text().as_str().to_string()
    }
}

impl PartialEq for DurationRef {
    fn eq(&self, other: &Self) -> bool {
        crn::place(&self.0) == crn::place(&other.0) || self.equals(other)
    }
}

impl Eq for DurationRef {}

impl std::hash::Hash for DurationRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i64(self.hashed());
    }
}

impl PartialOrd for DurationRef {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(if self == other {
            std::cmp::Ordering::Equal
        } else if self.is_less(other) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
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

impl std::fmt::Display for DurationRef {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.text())
    }
}

/// A moment on a clock that only goes forward. It has no date.
#[derive(Clone, Debug)]
pub struct Instant {
    _nanos: i64,
}

pub type InstantRef = crn::Ref<Instant>;

impl Instant {
    /// The moment when it is made.
    pub fn new() -> Self {
        let _nanos: i64 = _nanos_now();
        Instant { _nanos }
    }
}

impl InstantRef {
    pub fn new() -> Self {
        Instant::new().into()
    }

    /// The time since then.
    pub fn elapsed(&self) -> DurationRef {
        InstantRef::new().duration_since(self)
    }

    /// The time from an earlier moment to this one, or a zero duration when that is the later one.
    pub fn duration_since(&self, earlier: &InstantRef) -> DurationRef {
        let value: i64 = self.borrow()._nanos;
        let other_value: i64 = earlier.borrow()._nanos;
        DurationRef::from(Duration::new(crn::first(&[(crn::int(value) - other_value).at(135), 0], 135, |a, b| crn::order_any(b, a, 135)).clone()))
    }

    /// Whether it is the earlier one.
    pub fn is_less(&self, other: &InstantRef) -> bool {
        self.borrow()._nanos < other.borrow()._nanos
    }

    /// Whether it is no later than another.
    pub fn is_at_most(&self, other: &InstantRef) -> bool {
        self.borrow()._nanos <= other.borrow()._nanos
    }

    /// Whether both are the same moment.
    pub fn equals(&self, other: &InstantRef) -> bool {
        self.borrow()._nanos == other.borrow()._nanos
    }

    /// The hash of the instant's clock reading.
    pub fn hashed(&self) -> i64 {
        crn::hash(&self.borrow()._nanos)
    }
}

impl PartialEq for InstantRef {
    fn eq(&self, other: &Self) -> bool {
        crn::place(&self.0) == crn::place(&other.0) || self.equals(other)
    }
}

impl Eq for InstantRef {}

impl std::hash::Hash for InstantRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i64(self.hashed());
    }
}

impl PartialOrd for InstantRef {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(if self == other {
            std::cmp::Ordering::Equal
        } else if self.is_less(other) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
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
    let mut text: String = crn::fixed(value, 3).to_string();
    while text.ends_with("0") {
        text = crn::text_slice(&text, 0, -1).to_owned();
    }
    crn::remove_suffix(&text, ".").to_owned() + unit
}

/// A non-negative number of seconds, rounded to the nearest nanosecond.
pub fn seconds(value: f64) -> DurationRef {
    if !(value >= 0.0) {
        let text: &str = "a duration is never negative";
        panic!("std/time.crn:91: {}", text);
    }
    let whole: i64 = crn::whole(value, 92);
    let fraction: i64 = crn::round((value - (whole as f64)) * 1000000000_f64, 93);
    DurationRef::from(Duration::new((crn::int((crn::int(whole) * 1000000000_i64).at(94)) + fraction).at(94)))
}

/// A span of whole milliseconds.
pub fn milliseconds(value: i64) -> DurationRef {
    DurationRef::from(Duration::new((crn::int(value) * 1000000_i64).at(99)))
}

/// A span of whole microseconds.
pub fn microseconds(value: i64) -> DurationRef {
    DurationRef::from(Duration::new((crn::int(value) * 1000_i64).at(104)))
}

/// A span of nanoseconds.
pub fn nanoseconds(value: i64) -> DurationRef {
    DurationRef::from(Duration::new(value))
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
pub fn sleep_duration(duration: &DurationRef) {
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
    (crn::int(_unix_nanos()) / 1000000000_i64).at(177)
}

/// The whole milliseconds since the beginning of 1970 in UTC.
pub fn unix_timestamp_millis() -> i64 {
    (crn::int(_unix_nanos()) / 1000000_i64).at(182)
}

/// The seconds since the beginning of 1970 in UTC with their fraction, as `time.time()` of Python.
pub fn unix_timestamp_float() -> f64 {
    crn::divide_ints(_unix_nanos(), 1000000000_i64, 187)
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Gives the place of an object, which no other one has meanwhile.
    pub fn place<T>(one: &Shared<T>) -> *const () {
        std::rc::Rc::as_ptr(one).cast()
    }

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct Ref<T>(pub(super) Shared<T>);

    impl<T> Clone for Ref<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for Ref<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            place(&self.0) == place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for Ref<T> {
        type Target = Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for Ref<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for Ref<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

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

    /// The first value that no other comes before, or a stop that names the line when there is none.
    pub fn first<T: Copy>(all: impl IntoIterator<Item = T>, line: u32, order: impl Fn(T, T) -> std::cmp::Ordering) -> T {
        let best = all.into_iter().reduce(|best, one| if order(one, best).is_lt() { one } else { best });
        match best {
            Some(best) => best,
            None => panic!("std/time.crn:{line}: the list is empty"),
        }
    }

    /// What has a number that is the same for all that is equal to it.
    pub trait Hashed {
        /// The number. That of an int is the one of Python.
        fn hashed(&self) -> i64;
    }

    /// The modulus of Python integer hashes on a 64-bit machine.
    const MODULUS: i64 = (1 << 61) - 1;

    impl Hashed for u64 {
        fn hashed(&self) -> i64 {
            (*self % MODULUS as u64) as i64
        }
    }

    impl Hashed for i64 {
        fn hashed(&self) -> i64 {
            match *self % MODULUS {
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

    /// `a / b`, rounded down.
    fn whole_part(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let whole = a.checked_div(b).ok_or(TOO_LARGE)?;
        Ok(if a % b != 0 && (a < 0) != (b < 0) { whole - 1 } else { whole })
    }

    /// What is left of `a` after that, which has the sign of `b`.
    fn rest(a: i64, b: i64) -> Result<i64, &'static str> {
        if b == 0 {
            return Err("division by zero");
        }
        let rest = a.wrapping_rem(b);
        Ok(if rest != 0 && (rest < 0) != (b < 0) { rest + b } else { rest })
    }

    steps! {
        Div div whole_part;
        Rem rem rest;
    }

    /// Compares two values, of which neither may be NaN.
    pub fn order_any<T: PartialOrd + ?Sized>(left: &T, right: &T, line: u32) -> std::cmp::Ordering {
        match left.partial_cmp(right) {
            Some(order) => order,
            None => panic!("std/time.crn:{line}: NaN has no order"),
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
