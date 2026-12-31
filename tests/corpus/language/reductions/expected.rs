// Made by Carnelian from main.crn. Change that file, not this one.

//! Comprehensions consumed in place, and comparisons at storage width.

pub use crn::ParseError;

pub fn wide(a: u64, b: u64, c: u64, numbers: &[u64]) -> bool {
    let holds: bool = a < b && b <= c;
    let holds: bool = holds && numbers.iter().any(|entry| entry == &b);
    return holds && c != a;
}

pub fn some(values: &crn::Shared<Vec<i64>>) -> crn::Shared<Vec<i64>> {
    crn::shared(values.borrow().iter().copied().filter(|&n| [1, 2, 4].contains(&n)).collect())
}

pub fn joined(words: &[String], separator: &str) -> String {
    crn::join_text(words.iter().map(String::as_str).filter(|&word| word != "skip"), separator)
}

pub fn best(words: &[String]) -> String {
    let words: Vec<String> = words.iter().map(String::as_str).filter(|&w| !w.is_empty()).map(|w| w.to_owned()).collect();
    let mut value: Option<(i64, i64)> = None;
    for index in crn::range(0_i64, words.len() as i64, 1_i64, 17) {
        let w: &str = crn::item(&words, index, 17);
        let other_value: Option<(i64, i64)> = crn::best(value, w.chars().count() as i64, index, |a, b| crn::order_any(b, a, 17));
        value = other_value;
    }
    crn::item(&words, crn::winner(value, 17), 17).to_owned()
}

pub fn integers(words: &[String]) -> Result<i64, crn::ParseError> {
    let numbers: Vec<i64> = words.iter().map(String::as_str).filter(|&w| !w.is_empty()).map(|w| crn::parse_int(w)).collect::<Result<_, _>>()?;
    Ok(crn::sum(&numbers, 21))
}

pub fn least(words: &[String]) -> Result<f64, crn::ParseError> {
    let numbers: Vec<f64> = words.iter().map(String::as_str).map(|w| crn::parse_float(w)).collect::<Result<_, _>>()?;
    Ok(crn::first(&numbers, 25, |a, b| crn::order(*a, *b, 25)).clone())
}

pub fn selected() -> crn::Shared<Vec<String>> {
    crn::shared(["".to_owned(), "a".to_owned(), "b".to_owned()].iter().map(String::as_str).filter(|&w| !w.is_empty()).map(|w| w.to_owned()).collect())
}

pub fn combine(words: Vec<String>, suffix: &crn::Shared<Vec<String>>) -> crn::Shared<Vec<String>> {
    let words: Vec<String> = words;
    crn::shared({
        let mut joined = words;
        joined.extend_from_slice(crn::slice(&*suffix.borrow(), 1, i64::MAX));
        joined
    })
}

pub fn main() {
    let xs: crn::Shared<Vec<i64>> = some(&crn::shared(vec![1, 2, 3, 4]));
    let total: i64 = crn::sum(xs.borrow().iter().copied().map(|x| (crn::int(x) * x).at(38)), 38);
    let value: i64 = crn::first(xs.borrow().iter().copied().filter(|&x| x > 1), 38, |a, b| a.cmp(&b));
    let other_value: i64 = crn::first(xs.borrow().iter().copied(), 38, |a, b| b.cmp(&a));
    println!("{} {} {} {}", crn::repr(&xs), total, value, other_value);
    let holds: bool = xs.borrow().iter().copied().any(|x| x == 1);
    let other_holds: bool = xs.borrow().iter().copied().all(|x| x < 5);
    println!("{} {}", crn::bool_text(holds), crn::bool_text(other_holds));
    let values: Vec<f64> = vec![1e16, 1.0, -1e16];
    let total: f64 = crn::sum_floats(values.iter().copied());
    let other_total: i64 = crn::sum(xs.borrow().iter().copied().filter(|&x| x < 0), 41);
    println!("{} {}", crn::float_text(total), other_total);
    println!("{}", crn::sum([9223372036854775807_i64, 1, -1].iter().copied(), 42));
    let words: crn::Shared<Vec<String>> = crn::shared(vec!["".to_owned(), "two".to_owned(), "skip".to_owned(), "one".to_owned(), "".to_owned()]);
    let joined: String = joined(&*words.borrow(), ":");
    let best: String = best(&*words.borrow());
    let mut items: Vec<String> = Vec::new();
    let words_ = words.borrow();
    for word in words_.iter().map(String::as_str) {
        items.push(word.to_owned());
    }
    drop(words_);
    println!("{} {} {}", joined, best, items.join("").as_str());
    let combine: crn::Shared<Vec<String>> = combine(crn::take_shared(selected(), 45), &words);
    let words = words.borrow();
    let word: &str = crn::item(&*words, 1, 45);
    let holds: bool = ["one".to_owned(), "two".to_owned()].iter().any(|entry| entry == word);
    drop(words);
    println!("{} {}", crn::repr(&combine), crn::bool_text(holds));
    println!("{}", crn::stop(integers(&vec!["1".to_owned(), "".to_owned(), "3".to_owned()]), 46));
    match integers(&vec!["1".to_owned(), "oops".to_owned()]) {
        Ok(integers) => {
            println!("{}", integers);
        }
        Err(_integers) => {
            println!("not a number");
        }
    }
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Gives what an object holds, if this is its only name.
    pub fn alone<T>(one: Shared<T>) -> Option<T> {
        std::rc::Rc::into_inner(one).map(std::cell::RefCell::into_inner)
    }

    /// The first item wins a tie. Each later key competes only with the winner so far.
    pub fn best<K>(old: Option<(K, i64)>, key: K, at: i64, order: impl Fn(&K, &K) -> std::cmp::Ordering) -> Option<(K, i64)> {
        if let Some((previous, _)) = &old {
            if !order(&key, previous).is_lt() { return old; }
        }
        Some((key, at))
    }

    /// The winning position, or a stop where the empty input was given.
    pub fn winner<K>(best: Option<(K, i64)>, line: u32) -> i64 {
        match best {
            Some((_, at)) => at,
            None => panic!("main.crn:{line}: the list is empty"),
        }
    }

    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// The first value that no other comes before, or a stop that names the line when there is none.
    pub fn first<T: Copy>(all: impl IntoIterator<Item = T>, line: u32, order: impl Fn(T, T) -> std::cmp::Ordering) -> T {
        let best = all.into_iter().reduce(|best, one| if order(one, best).is_lt() { one } else { best });
        match best {
            Some(best) => best,
            None => panic!("main.crn:{line}: the list is empty"),
        }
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

    /// The order of two floats, or a stop that names the line when one is NaN.
    pub fn order(a: f64, b: f64, line: u32) -> std::cmp::Ordering {
        match a.partial_cmp(&b) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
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

    /// The ints from `from` up to `to`, or down to it, or a stop that names the line when the steps
    /// are 0.
    pub fn range(from: i64, to: i64, step: i64, line: u32) -> impl Iterator<Item = i64> {
        if step == 0 {
            panic!("main.crn:{line}: with steps of 0 this never ends");
        }

        let all = std::iter::successors(Some(from), move |at| at.checked_add(step));
        all.take_while(move |at| if step > 0 { *at < to } else { *at > to })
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

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
        }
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

    impl<T: Repr> Repr for Shared<T> {
        fn write(&self, out: &mut String) {
            self.borrow().write(out);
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

    /// The sum of ints, or a stop that names the line when it does not fit.
    pub fn sum(all: impl IntoIterator<Item = impl std::borrow::Borrow<i64>>, line: u32) -> i64 {
        let sum: i128 = all.into_iter().map(|one| i128::from(*one.borrow())).sum();
        match i64::try_from(sum) {
            Ok(sum) => sum,
            Err(_) => panic!("main.crn:{line}: the result does not fit into int"),
        }
    }

    /// The sum of floats, with what each step loses added at the end.
    pub fn sum_floats(all: impl IntoIterator<Item = impl std::borrow::Borrow<f64>>) -> f64 {
        let (mut sum, mut lost) = (0.0_f64, 0.0_f64);

        for one in all {
            let one = *one.borrow();
            let next = sum + one;
            lost += if sum.abs() >= one.abs() { (sum - next) + one } else { (one - next) + sum };
            sum = next;
        }
        if lost.is_finite() { sum + lost } else { sum }
    }

    /// Gives a thing itself, and stops where another name still has it.
    pub fn take_shared<T>(value: Shared<T>, line: u32) -> T {
        match alone(value) {
            Some(inside) => inside,
            None => panic!("main.crn:{line}: this is given away, and something else still has it"),
        }
    }
}
