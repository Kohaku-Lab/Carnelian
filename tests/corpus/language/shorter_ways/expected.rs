// Made by Carnelian from main.crn. Change that file, not this one.

//! Errors that go to the caller, loops with numbers, lists that a loop fills, and sorting.

#[derive(Clone, Debug)]
pub struct Bad {
    pub text: String,
    pub at: i64,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl Bad {
    pub fn new(text: String, at: i64) -> Self {
        Self { text, at, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
        self
    }
}

impl std::fmt::Display for Bad {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Bad(text={}, at={:?})", crn::repr(&self.text), self.at)
    }
}

impl std::error::Error for Bad {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Clone, Debug)]
pub struct Worse {
    pub text: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl Worse {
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

impl std::fmt::Display for Worse {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Worse(text={})", crn::repr(&self.text))
    }
}

impl std::error::Error for Worse {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Rank {
    pub name: String,
    pub level: i64,
}

pub type RankRef = crn::Ref<Rank>;

impl Rank {
    pub fn new(name: String, level: i64) -> Self {
        Self { name, level }
    }
}

impl RankRef {
    pub fn new(name: String, level: i64) -> Self {
        Rank::new(name, level).into()
    }

    pub fn is_less(&self, other: &RankRef) -> bool {
        self.borrow().level < other.borrow().level
    }
}

impl PartialOrd for RankRef {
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
}

#[derive(Debug)]
pub enum EitherError {
    Bad(Bad),
    Worse(Worse),
}

impl std::fmt::Display for EitherError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EitherError::Bad(error) => error.fmt(out),
            EitherError::Worse(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for EitherError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            EitherError::Bad(error) => error.source(),
            EitherError::Worse(error) => error.source(),
        }
    }
}

impl From<Bad> for EitherError {
    fn from(error: Bad) -> Self {
        EitherError::Bad(error)
    }
}

impl From<Worse> for EitherError {
    fn from(error: Worse) -> Self {
        EitherError::Worse(error)
    }
}

pub fn number(text: &str) -> Result<i64, Bad> {
    let result = crn::parse_int(text);
    let t1 = match result {
        Ok(value) => value,
        Err(error2) => return Err(Bad::new(text.to_owned(), 0_i64).because(error2)),
    };
    Ok(t1)
}

pub fn same(text: &str) -> Result<i64, Bad> {
    number(text)
}

pub fn either(text: &str) -> Result<i64, EitherError> {
    if text == "" {
        return Err(EitherError::Worse(Worse::new("empty".to_owned())));
    }
    let value: i64 = number(text)?;
    Ok((crn::int(value) + 1_i64).at(33))
}

pub fn told(said: &crn::Shared<Vec<String>>, text: &str) -> Result<i64, Worse> {
    let result = crn::parse_int(text);
    let t3 = match result {
        Ok(value) => value,
        Err(error4) => {
            let t6: String = "not ".to_owned() + text;
            let said = said.borrow();
            let t9: String = t6 + crn::item(&*said, 0, 37);
            drop(said);
            return Err(Worse::new(t9).because(error4));
        }
    };
    let value: i64 = t3;
    said.borrow_mut().push("fine".to_owned());
    Ok(value)
}

pub fn numbered(texts: &crn::Shared<Vec<String>>) -> Result<i64, Bad> {
    let mut total: i64 = 0;
    for (at, text) in (1_i64..).zip(texts.borrow().iter().map(String::as_str)) {
        if text == "skip" {
            continue;
        }
        if text == "stop" {
            break;
        }
        let t21 = crn::parse_int(text).map_err(|error| Bad::new(text.to_owned(), at).because(error))?;
        total = (crn::int(total) + (crn::int(at) * t21).at(49)).at(49);
    }
    Ok(total)
}

pub fn try_all(texts: &crn::Shared<Vec<String>>) {
    for text in texts.borrow().iter().map(String::as_str) {
        'done1: {
            enum Failed1 {
                Bad(Bad),
                Worse(Worse),
            }
            let failed: Failed1 = 'tried1: {
                let result = either(text);
                let t11 = match result {
                    Ok(value) => value,
                    Err(error12) => {
                        match error12 {
                            EitherError::Bad(error) => {
                                break 'tried1 Failed1::Bad(error);
                            }
                            EitherError::Worse(error) => {
                                break 'tried1 Failed1::Worse(error);
                            }
                        }
                    }
                };
                let result = same(text);
                let t13 = match result {
                    Ok(value) => value,
                    Err(error14) => {
                        break 'tried1 Failed1::Bad(error14);
                    }
                };
                println!("{} {}", t11, t13);
                break 'done1;
            };
            match failed {
                Failed1::Bad(error) => {
                    println!("bad {} {}", error.text.as_str(), error.at);
                }
                Failed1::Worse(error) => {
                    println!("worse {}", error.text.as_str());
                }
            }
        }
    }
}

pub fn fill(words: &crn::Shared<Vec<String>>) -> crn::Shared<Vec<String>> {
    let mut found: Vec<String> = (0_i64..).zip(words.borrow().iter().map(String::as_str)).map(|(at, word)| format!("{}:{}", at, word)).collect();
    found.push("end".to_owned());
    crn::shared(found)
}

pub fn twice(rows: &crn::Shared<Vec<crn::Shared<Vec<i64>>>>) -> crn::Shared<Vec<i64>> {
    let counts: Vec<i64> = rows.borrow().iter().map(|row| row.borrow().len() as i64).collect();
    let more: Vec<i64> = counts.iter().copied().map(|count| (crn::int(count) * 2_i64).at(73)).collect();
    println!("{} {}", crn::repr(&counts), crn::repr(&more));
    crn::shared(counts)
}

pub fn sorting(turned: bool) {
    let mut pairs: Vec<(String, i64)> = vec![("b".to_owned(), 2), ("a".to_owned(), 2), ("c".to_owned(), 1), ("d".to_owned(), 3)];
    let mut t22: Vec<(String, i64)> = pairs.to_vec();
    crn::sort_by_key(&mut t22, |one| one.1, std::cmp::Ord::cmp);
    println!("{}", crn::repr(&t22));
    let mut t31: Vec<(String, i64)> = pairs.to_vec();
    crn::sort_by_key(&mut t31, |one| one.1, |a, b| crn::order_any(b, a, 81));
    println!("{}", crn::repr(&t31));
    let mut t41: Vec<(String, i64)> = pairs.to_vec();
    crn::sort_by_key(&mut t41, |one| one.1, |left, right| if turned { crn::order_any(right, left, 82) } else { crn::order_any(left, right, 82) });
    println!("{}", crn::repr(&t41));
    println!("{}", crn::repr(&pairs));
    pairs.sort();
    println!("{}", crn::repr(&pairs));
    pairs.sort_by(|left, right| if turned { crn::order_any(right, left, 87) } else { crn::order_any(left, right, 87) });
    println!("{}", crn::repr(&pairs));
    let prices: crn::Shared<Vec<f64>> = crn::shared(vec![2.5, 0.5, 1.5]);
    let other: crn::Shared<Vec<f64>> = prices.clone();
    prices.borrow_mut().sort_by(|a, b| crn::order(*b, *a, 92));
    let mut t55: Vec<f64> = prices.borrow().to_vec();
    t55.sort_by(|a, b| crn::order(*a, *b, 93));
    println!("{} {}", crn::repr(&other), crn::repr(&t55));
    let t58: Rank = Rank::new("x".to_owned(), 2_i64);
    let t61: Rank = Rank::new("y".to_owned(), 1_i64);
    let mut ranks: Vec<RankRef> = vec![RankRef::from(t58), RankRef::from(t61)];
    {
        let mut sorting = std::mem::take(&mut ranks);
        crn::by_less(&mut sorting, false, |a, b| a < b);
        crn::move_all(&mut sorting, &mut ranks, 96)
    };
    let t63: Vec<String> = ranks.iter().map(|one| one.borrow().name.clone()).collect();
    println!("{}", crn::repr(&t63));
}

pub fn main() {
    try_all(&crn::shared(vec!["4".to_owned(), "x".to_owned(), "".to_owned()]));
    let said: crn::Shared<Vec<String>> = crn::shared(vec!["!".to_owned()]);
    for text in ["7".to_owned(), "q".to_owned()].iter().map(String::as_str) {
        match told(&said, text) {
            Ok(t21) => {
                println!("{}", t21);
            }
            Err(error) => {
                println!("worse {} {}", error.text.as_str(), crn::repr(&said));
            }
        }
    }
    let t29: Vec<String> = vec!["1".to_owned(), "skip".to_owned(), "3".to_owned()];
    let t33: Vec<String> = vec!["2".to_owned(), "stop".to_owned(), "x".to_owned()];
    let t36: Vec<String> = vec!["1".to_owned(), "x".to_owned()];
    for texts in [crn::shared(t29), crn::shared(t33), crn::shared(t36)].iter() {
        match numbered(texts) {
            Ok(t45) => {
                println!("{}", t45);
            }
            Err(error) => {
                println!("bad {} {}", error.text.as_str(), error.at);
            }
        }
    }
    let t54: crn::Shared<Vec<String>> = fill(&crn::shared(vec!["a".to_owned(), "b".to_owned()]));
    let t56: crn::Shared<Vec<String>> = fill(&crn::shared(Vec::new()));
    println!("{} {}", crn::repr(&t54), crn::repr(&t56));
    let t58: Vec<i64> = vec![1];
    let t59: Vec<i64> = Vec::new();
    let t62: Vec<i64> = vec![2, 3];
    println!("{}", crn::repr(&twice(&crn::shared(vec![crn::shared(t58), crn::shared(t59), crn::shared(t62)]))));
    sorting(true);
    sorting(false);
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

    /// The first run and binary insertions keep comparisons observable on short inputs.
    pub fn by_less<T>(items: &mut [T], reverse: bool, less: impl Fn(&T, &T) -> bool) {
        if reverse { items.reverse(); }
        if items.len() >= 64 {
            by_position(items, less);
        } else {
            let first = run(items, &less);
            for end in first..items.len() {
                let (mut low, mut high) = (0, end);
                while low < high {
                    let mid = (low + high) / 2;
                    if less(&items[end], &items[mid]) { high = mid; } else { low = mid + 1; }
                }

                items[low..=end].rotate_right(1);
            }
        }
        if reverse { items.reverse(); }
    }

    /// A later item comes first only when it is strictly smaller.
    fn by_position<T>(items: &mut [T], less: impl Fn(&T, &T) -> bool) {
        let mut from: Vec<_> = (0..items.len()).collect();
        from.sort_unstable_by(|&a, &b| {
            let order = a.cmp(&b);
            if a != b && less(&items[a.max(b)], &items[a.min(b)]) { order.reverse() } else { order }
        });

        for start in 0..from.len() {
            let mut at = start;
            while from[at] != start {
                let next = std::mem::replace(&mut from[at], at);
                items.swap(at, next);
                at = next;
            }
            from[at] = at;
        }
    }

    /// The length of the initial ordered stretch, with equal parts in their original order.
    fn run<T>(items: &mut [T], less: impl Fn(&T, &T) -> bool) -> usize {
        let mut n = 1;
        while n < items.len() && !less(&items[n], &items[n - 1]) { n += 1; }
        if n >= items.len() || (n > 1 && less(&items[0], &items[n - 1])) { return n; }
        items[..n].reverse();

        let mut equal = n;
        n += 1;
        while n < items.len() {
            if less(&items[n], &items[n - 1]) {
                items[equal..n].reverse();
                equal = n;
            } else if less(&items[n - 1], &items[n]) { break; }
            n += 1;
        }

        items[equal..n].reverse();
        items[..n].reverse();
        while n < items.len() && !less(&items[n], &items[n - 1]) { n += 1; }
        n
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

    impl Repr for f64 {
        fn write(&self, out: &mut String) {
            *out += &float_text(*self);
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

    macro_rules! tuples {
        ($($($part:ident $at:tt)*;)*) => {$(
            impl<$($part: Repr),*> Repr for ($($part,)*) {
                fn write(&self, out: &mut String) {
                    let parts: &[&dyn Repr] = &[$(&self.$at),*];
                    out.push('(');
                    for (at, part) in parts.iter().enumerate() {
                        *out += if at > 0 { ", " } else { "" };
                        part.write(out);
                    }
                    *out += if parts.len() == 1 { ",)" } else { ")" };
                }
            }
        )*};
    }

    tuples! {
        A 0;
        A 0 B 1;
        A 0 B 1 C 2;
        A 0 B 1 C 2 D 3;
        A 0 B 1 C 2 D 3 E 4;
        A 0 B 1 C 2 D 3 E 4 F 5;
        A 0 B 1 C 2 D 3 E 4 F 5 G 6;
        A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7;
    }

    /// Reads each key once, in the original order, and keeps it beside the value.
    pub fn sort_by_key<T, K>(
        all: &mut Vec<T>,
        key: impl Fn(&T) -> K,
        order: impl Fn(&K, &K) -> std::cmp::Ordering,
    ) {
        let mut pairs: Vec<_> = all.drain(..).map(|one| (key(&one), one)).collect();
        pairs.sort_by(|a, b| order(&a.0, &b.0));
        all.extend(pairs.into_iter().map(|pair| pair.1));
    }

    /// A text without the space at both ends.
    pub fn strip(text: &str) -> &str {
        text.trim_matches(|one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
    }

    /// Moves all items into a list that is empty. If somebody put something there, this stops and names the line.
    pub fn move_all<T>(from: &mut Vec<T>, to: &mut Vec<T>, line: u32) {
        if !to.is_empty() {
            panic!("main.crn:{line}: the list changed while it was being sorted");
        }
        std::mem::swap(from, to);
    }
}
