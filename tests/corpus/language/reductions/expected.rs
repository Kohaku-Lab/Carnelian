// Made by Carnelian from main.crn. Change that file, not this one.

//! Comprehensions consumed in place, and comparisons at storage width.

pub use crn::ParseError;

pub fn wide(a: u64, b: u64, c: u64, numbers: &[u64]) -> bool {
    let t6: bool = a < b && b <= c;
    let t5: bool = t6 && numbers.iter().any(|entry| entry == &b);
    return t5 && c != a;
}

pub fn some(values: &crn::Shared<Vec<i64>>) -> crn::Shared<Vec<i64>> {
    let t2: Vec<i64> = values.borrow().iter().copied().filter(|&n| vec![1, 2, 4].contains(&n)).collect();
    crn::shared(t2)
}

pub fn joined(words: &[String], separator: &str) -> String {
    let t3: Vec<String> = words.iter().map(String::as_str).filter(|&word| word != "skip").map(|word| word.to_owned()).collect();
    t3.join(separator)
}

pub fn best(words: &[String]) -> String {
    let t3: Vec<String> = words.iter().map(String::as_str).filter(|&w| !w.is_empty()).map(|w| w.to_owned()).collect();
    let t12: Vec<i64> = t3.iter().map(|w| w.chars().count() as i64).collect();
    let t20: i64 = crn::first_at(&t12, 17, |a, b| crn::order_any(b, a, 17));
    crn::item(&t3, t20, 17).to_owned()
}

pub fn integers(words: &[String]) -> Result<i64, crn::ParseError> {
    let t2: Vec<i64> = words.iter().map(String::as_str).filter(|&w| !w.is_empty()).map(|w| crn::parse_int(w)).collect::<Result<_, _>>()?;
    Ok(crn::sum(&t2, 21))
}

pub fn least(words: &[String]) -> Result<f64, crn::ParseError> {
    let t2: Vec<f64> = words.iter().map(String::as_str).map(|w| crn::parse_float(w)).collect::<Result<_, _>>()?;
    Ok(crn::first(&t2, 25, |a, b| crn::order(*a, *b, 25)).clone())
}

pub fn selected() -> crn::Shared<Vec<String>> {
    let t1: Vec<String> = vec!["".to_owned(), "a".to_owned(), "b".to_owned()].iter().map(String::as_str).filter(|&w| !w.is_empty()).map(|w| w.to_owned()).collect();
    crn::shared(t1)
}

pub fn combine(words: Vec<String>, suffix: &crn::Shared<Vec<String>>) -> crn::Shared<Vec<String>> {
    let words: Vec<String> = words;
    let t5: Vec<String> = crn::slice(&*suffix.borrow(), 1, i64::MAX).to_vec();
    let t6: Vec<String> = {
        let mut joined = words;
        joined.extend_from_slice(&t5);
        joined
    };
    crn::shared(t6)
}

pub fn main() {
    let xs: crn::Shared<Vec<i64>> = some(&crn::shared(vec![1, 2, 3, 4]));
    let t27: i64 = crn::sum(xs.borrow().iter().copied().map(|x| (crn::int(x) * x).at(38)), 38);
    let t38: i64 = crn::first(xs.borrow().iter().copied().filter(|&x| x > 1), 38, |a, b| a.cmp(&b));
    let t47: i64 = crn::first(xs.borrow().iter().copied(), 38, |a, b| b.cmp(&a));
    println!("{} {} {} {}", crn::repr(&xs), t27, t38, t47);
    let t48: bool = xs.borrow().iter().copied().any(|x| x == 1);
    let t60: bool = xs.borrow().iter().copied().all(|x| x < 5);
    println!("{} {}", crn::bool_text(t48), crn::bool_text(t60));
    let values: Vec<f64> = vec![1e16, 1.0, -1e16];
    let t84: f64 = crn::sum_floats(values.iter().copied());
    let t95: i64 = crn::sum(xs.borrow().iter().copied().filter(|&x| x < 0), 41);
    println!("{} {}", crn::float_text(t84), t95);
    println!("{}", crn::sum(vec![9223372036854775807_i64, 1, -1].iter().copied(), 42));
    let words: crn::Shared<Vec<String>> = crn::shared(vec!["".to_owned(), "two".to_owned(), "skip".to_owned(), "one".to_owned(), "".to_owned()]);
    let t116: String = joined(&*words.borrow(), ":");
    let t117: String = best(&*words.borrow());
    let mut t119: Vec<String> = Vec::new();
    let words_ = words.borrow();
    for word in words_.iter().map(String::as_str) {
        t119.push(word.to_owned());
    }
    drop(words_);
    println!("{} {} {}", t116, t117, t119.join("").as_str());
    let t130: crn::Shared<Vec<String>> = combine(crn::take_shared(selected(), 45), &words);
    let words = words.borrow();
    let t132: &str = crn::item(&*words, 1, 45);
    let t136: bool = vec!["one".to_owned(), "two".to_owned()].iter().any(|entry| entry == t132);
    drop(words);
    println!("{} {}", crn::repr(&t130), crn::bool_text(t136));
    println!("{}", crn::stop(integers(&vec!["1".to_owned(), "".to_owned(), "3".to_owned()]), 46));
    'done1: {
        #[allow(dead_code)]
        enum Failed1 {
            ParseError(crn::ParseError),
        }
        let failed: Failed1 = 'tried1: {
            let t145: Vec<String> = vec!["1".to_owned(), "oops".to_owned()];
            let result = integers(&t145);
            let t146 = match result {
                Ok(value) => value,
                Err(error147) => {
                    break 'tried1 Failed1::ParseError(error147);
                }
            };
            println!("{}", t146);
            break 'done1;
        };
        match failed {
            Failed1::ParseError(_error148) => {
                println!("not a number");
            }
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

    /// The number of the first value that no other comes before, or a stop that names the line when there is none.
    pub fn first_at<T>(
        all: &[T],
        line: u32,
        order: impl Fn(&T, &T) -> std::cmp::Ordering,
    ) -> i64 {
        let mut best = 0;
        for at in 1..all.len() {
            if order(&all[at], &all[best]).is_lt() {
                best = at;
            }
        }
        if all.is_empty() {
            panic!("main.crn:{line}: the list is empty");
        }
        best as i64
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
