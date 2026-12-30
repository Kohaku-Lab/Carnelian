// Made by Carnelian from main.crn. Change that file, not this one.

//! Comprehensions consumed in place, and comparisons at storage width.

pub use crn::ParseError;

pub fn wide(a: u64, b: u64, c: u64, numbers: &[u64]) -> bool {
    a < b && b <= c && numbers.contains(&b) && c != a
}

pub fn some(values: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    for &n in values {
        if [1, 2, 4].contains(&n) {
            out.push(n);
        }
    }
    out
}

pub fn joined(words: &[String], separator: &str) -> String {
    let mut joined = String::new();
    let mut first = true;
    for word in words {
        if word != "skip" {
            if !first {
                joined.push_str(separator);
            }
            first = false;
            joined.push_str(word);
        }
    }
    joined
}

pub fn best(words: &[String]) -> String {
    ({
        let mut best = crn::best::<&String>();
        for w in words {
            if !w.is_empty() {
                best.consider(w, |&a, &b| (b.chars().count() as i64).cmp(&(a.chars().count() as i64)));
            }
        }
        best.finish(17)
    }).clone()
}

pub fn integers(words: &[String]) -> Result<i64, ParseError> {
    let mut total = crn::total();
    for w in words {
        if !w.is_empty() {
            total.add(crn::parse_int(w)?);
        }
    }
    Ok(total.finish(21))
}

pub fn least(words: &[String]) -> Result<f64, ParseError> {
    let mut best = crn::best::<f64>();
    for w in words {
        best.consider(crn::parse_float(w)?, |&a, &b| a.partial_cmp(&b));
    }
    Ok(best.finish(25))
}

pub fn selected() -> Vec<String> {
    let mut out = Vec::new();
    for w in vec!["".to_owned(), "a".to_owned(), "b".to_owned()] {
        if !w.is_empty() {
            out.push(w);
        }
    }
    out
}

pub fn combine(words: Vec<String>, suffix: &[String]) -> Vec<String> {
    let mut joined = words;
    joined.extend_from_slice(crn::slice(suffix, 1, i64::MAX));
    joined
}

pub fn main() {
    let xs = some(&vec![1, 2, 3, 4]);
    println!("{} {} {} {}", crn::repr(&xs), {
        let mut total = crn::total();
        for &x in &xs {
            total.add((crn::int(x) * x).at(38));
        }
        total.finish(38)
    }, {
        let mut best_ = crn::best::<i64>();
        for &x in &xs {
            if x > 1 {
                best_.consider(x, |&a, &b| a.cmp(&b));
            }
        }
        best_.finish(38)
    }, {
        let mut best_ = crn::best::<i64>();
        for &x in &xs {
            best_.consider(x, |&a, &b| b.cmp(&a));
        }
        best_.finish(38)
    });
    println!("{} {}", crn::bool_text(xs.iter().any(|&x| x == 1)), crn::bool_text(xs.iter().all(|&x| x < 5)));
    let values = vec![1e16, 1.0, -1e16];
    println!("{} {}", crn::float_text({
        let mut total = crn::total_floats();
        for &x in &values {
            total.add(x);
        }
        total.finish()
    }), {
        let mut total = crn::total();
        for &x in &xs {
            if x < 0 {
                total.add(x);
            }
        }
        total.finish(41)
    });
    println!("{}", {
        let mut total = crn::total();
        for &x in &vec![9223372036854775807, 1, -1] {
            total.add(x);
        }
        total.finish(42)
    });
    let words = vec!["".to_owned(), "two".to_owned(), "skip".to_owned(), "one".to_owned(), "".to_owned()];
    println!("{} {} {}", joined(&words, ":"), best(&words), {
        let mut joined_ = String::new();
        for word in &words {
            joined_.push_str(word);
        }
        joined_
    });
    println!("{} {}", crn::repr(&combine(selected(), &words)), crn::bool_text({
        let item = crn::item(&words, 1, 45).clone();
        ["one", "two"].contains(&item.as_str())
    }));
    println!("{}", crn::stop(integers(&vec!["1".to_owned(), "".to_owned(), "3".to_owned()]), 46));
    let failed = 'tried1: {
        println!("{}", match integers(&vec!["1".to_owned(), "oops".to_owned()]) {
            Ok(value) => value,
            Err(error) => break 'tried1 Some(error),
        });
        None
    };
    if failed.is_some() {
        println!("not a number");
    }
}

mod crn {
    /// The first of the best items so far, and whether any comparison failed.
    pub struct Best<T> {
        item: Option<T>,
        unordered: bool,
    }

    /// Begins a search for a minimum or a maximum.
    pub fn best<T>() -> Best<T> {
        Best { item: None, unordered: false }
    }

    impl<T> Best<T> {
        /// Keeps the next item only if it comes before the current one.
        pub fn consider<R>(&mut self, item: T, order: impl Fn(&T, &T) -> R)
        where
            R: Into<Option<std::cmp::Ordering>>,
        {
            if let Some(old) = &self.item {
                match order(&item, old).into() {
                    Some(value) if value.is_lt() => {}
                    Some(_) => return,
                    None => self.unordered = true,
                }
            }
            self.item = Some(item);
        }

        /// Gives the best item, or stops if the items had no order or there were none.
        pub fn finish(self, line: u32) -> T {
            if self.unordered {
                panic!("main.crn:{line}: NaN has no order");
            }
            match self.item {
                Some(item) => item,
                None => panic!("main.crn:{line}: the list is empty"),
            }
        }
    }

    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// The shortest text that is read as the same float again.
    pub fn float_text(number: f64) -> String {
        if !number.is_finite() {
            return number.to_string().to_lowercase();
        }

        // As few digits as are needed. Of two texts that are as near, the last digit is even.
        let mut text = format!("{number:e}");
        let count = text.bytes().filter(u8::is_ascii_digit).count();
        let end = text.find('e').map_or(0, |at| text[at..].bytes().filter(u8::is_ascii_digit).count());
        let even = format!("{number:.*e}", count - end - 1);
        if even.parse() == Ok(number) {
            text = even;
        }

        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let power: i32 = power.parse().unwrap_or(0);

        if !(-4..16).contains(&power) {
            let sign = if power < 0 { '-' } else { '+' };
            return format!("{digits}e{sign}{:02}", power.abs());
        }
        let behind = (count - end) as i32 - 1 - power;
        format!("{number:.*}", behind.max(1) as usize)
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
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

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
        }
    }

    impl Repr for f64 {
        fn write(&self, out: &mut String) {
            *out += &float_text(*self);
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

    impl<T: Repr> Repr for [T] {
        fn write(&self, out: &mut String) {
            out.push('[');
            for (at, one) in self.iter().enumerate() {
                if at > 0 {
                    *out += ", ";
                }
                one.write(out);
            }
            out.push(']');
        }
    }

    impl<T: Repr> Repr for Vec<T> {
        fn write(&self, out: &mut String) {
            self.as_slice().write(out);
        }
    }

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    impl<T: Repr> Repr for Option<T> {
        fn write(&self, out: &mut String) {
            match self {
                Some(one) => one.write(out),
                None => *out += "None",
            }
        }
    }

    impl<T: Repr> Repr for Box<T> {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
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

    /// The sum so far.
    pub struct Total(i128);

    /// Begins a sum at zero.
    pub fn total() -> Total {
        Total(0)
    }

    impl Total {
        /// Adds another term.
        pub fn add(&mut self, term: i64) {
            self.0 += i128::from(term);
        }

        /// Gives the sum or stops if it does not fit.
        pub fn finish(self, line: u32) -> i64 {
            match i64::try_from(self.0) {
                Ok(value) => value,
                Err(_) => panic!("main.crn:{line}: the result does not fit into int"),
            }
        }
    }

    /// The sum so far and its correction.
    pub struct FloatTotal {
        sum: f64,
        lost: f64,
    }

    /// Begins a sum at zero.
    pub fn total_floats() -> FloatTotal {
        FloatTotal { sum: 0.0, lost: 0.0 }
    }

    impl FloatTotal {
        /// Adds a term and keeps the difference from its rounded sum.
        pub fn add(&mut self, term: f64) {
            let sum = self.sum;
            let next = sum + term;
            self.lost += if sum.abs() >= term.abs() { (sum - next) + term } else { (term - next) + sum };
            self.sum = next;
        }

        /// Gives the corrected sum.
        pub fn finish(self) -> f64 {
            if self.lost.is_finite() { self.sum + self.lost } else { self.sum }
        }
    }
}
