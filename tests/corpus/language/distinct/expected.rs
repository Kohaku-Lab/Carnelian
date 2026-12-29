// Made by Carnelian from main.crn. Change that file, not this one.

//! Event numbers and labels keep their identity, including inside collections.

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Eq, Ord, Hash)]
pub struct EventNo(pub u64);

impl std::fmt::Display for EventNo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

#[derive(Clone, Debug, Default, PartialEq, PartialOrd, Eq, Ord, Hash)]
pub struct Label(pub String);

impl std::fmt::Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Reading(pub f64);

impl std::fmt::Display for Reading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crn::float_text(self.0))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Level(pub f32);

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crn::float_text(f64::from(self.0)))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Eq, Ord, Hash)]
pub struct Count(pub i64);

impl std::fmt::Display for Count {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl crn::Repr for Count {
    fn write(&self, out: &mut String) {
        crn::Repr::write(&self.0, out);
    }
}

impl crn::Repr for EventNo {
    fn write(&self, out: &mut String) {
        crn::Repr::write(&self.0, out);
    }
}

impl crn::Repr for Label {
    fn write(&self, out: &mut String) {
        crn::Repr::write(&self.0, out);
    }
}

impl crn::Repr for Reading {
    fn write(&self, out: &mut String) {
        crn::Repr::write(&self.0, out);
    }
}

#[derive(Clone, Debug, PartialEq, Copy, Eq)]
pub enum Entry {
    Empty,
    Issued { ticket: Ticket },
}

impl crn::Repr for Entry {
    fn write(&self, out: &mut String) {
        match self {
            Self::Empty => *out += "Entry.Empty",
            Self::Issued { ticket } => {
                *out += "Entry.Issued(";
                *out += "ticket=";
                crn::Repr::write(ticket, out);
                *out += ")";
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Copy, Default, Eq)]
pub struct Ticket {
    pub number: EventNo,
    pub count: Count,
}

impl Ticket {
    pub fn new(number: EventNo, count: Count) -> Self {
        Self { number, count }
    }
}

impl crn::Repr for Ticket {
    fn write(&self, out: &mut String) {
        *out += "Ticket(";
        *out += "number=";
        crn::Repr::write(&self.number, out);
        *out += ", count=";
        crn::Repr::write(&self.count, out);
        *out += ")";
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub tickets: Vec<Ticket>,
    pub status: Option<Entry>,
}

impl Board {
    pub fn new(tickets: Vec<Ticket>, status: Option<Entry>) -> Self {
        Self { tickets, status }
    }
}

pub fn next_ticket(ticket: &Ticket) -> Ticket {
    Ticket::new(EventNo(crn::fit::<u64>((crn::int(crn::count(ticket.number.0, 28)) + 1).at(28), 28)), ticket.count)
}

pub fn main() {
    let number = EventNo(5);
    let ticket = Ticket::new(number, Count(2));
    let mut board = Board::new(vec![ticket.clone()], Some(Entry::Empty));
    board.status = Some(Entry::Issued { ticket: ticket.clone() });
    crn::check(board.status.as_ref().unwrap(), &Entry::Empty, |a, b| a != b, "main.crn:36: assert board.status != Entry.Empty");
    crn::check(&number, &next_ticket(&ticket).number, |a, b| a < b, "main.crn:37: assert number < next_ticket(ticket).number");
    assert!(EventNo(5) == number && number.0 == 5, "main.crn:38: assert EventNo(5) == number and int(number) == 5");
    println!("{number} {} {} {}", number.to_string(), ticket.count, crn::repr(&vec![number]));
    let names = carnelian_std::Dict::from([(number, Label("open".to_owned()))]);
    crn::check(crn::entry(&names, &number, 41), &Label("open".to_owned()), |a, b| a == b, "main.crn:41: assert names[number] == Label(\"open\")");
    assert!(crn::hash(crn::entry(&names, &number, 42).0.as_str()) == crn::hash("open") && crn::hash(&(number.0 as i64)) == crn::hash(&5), "main.crn:42: assert hash(names[number]) == hash(\"open\") and hash(number) == hash(5)");
    println!("{} {} {}", crn::repr(&names), crn::entry(&names, &number, 43), crn::entry(&names, &number, 43).to_string());
    crn::check(&Label("a".to_owned()), &Label("b".to_owned()), |a, b| a < b, "main.crn:44: assert Label(\"a\") < Label(\"b\")");
    crn::check(&EventNo(5), &carnelian_std::Set::from([number]), |a, b| b.contains(a), "main.crn:45: assert EventNo(5) in {number}");
    crn::check(&f64::from(Level(1.5).0), &1.5, |a, b| a == b, "main.crn:46: assert float(Level(1.5)) == 1.5");
    println!("{} {} {}", Reading(3.0), Level(1.25), crn::float_text(Reading(3.0).0));
    println!("{}", crn::repr(&({
        let mut own = vec![EventNo(7), number];
        own.sort_by(|&a, &b| a.cmp(&b));
        own
    })));
    println!("{}", crn::repr(&({
        let mut own_ = vec![Reading(7.0), Reading(4.0)];
        own_.sort_by(|&a, &b| crn::order_any(&a, &b, 49));
        own_
    })));
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// Check a pair and show both values if the comparison fails.
    #[track_caller]
    pub fn check<A: Repr + ?Sized, B: Repr + ?Sized>(
        left: &A,
        right: &B,
        holds: impl FnOnce(&A, &B) -> bool,
        line: &str,
    ) {
        assert!(holds(left, right), "{line}\n  left = {}, right = {}", repr(left), repr(right));
    }

    /// The count as an int, or a stop that names the line when it does not fit into one.
    pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
        match count.try_into() {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {count} does not fit into int"),
        }
    }

    /// The value for a key, or a stop that names the line.
    pub fn entry<'a, K, V, Q>(all: &'a carnelian_std::Dict<K, V>, key: &Q, line: u32) -> &'a V
    where
        Q: ?Sized + std::fmt::Debug + std::hash::Hash + carnelian_std::Equivalent<K>,
    {
        match all.get(key) {
            Some(value) => value,
            None => panic!("main.crn:{line}: there is no key {key:?}"),
        }
    }

    /// The number as an int of the size that is needed, if it is one of them.
    pub fn fit<T: TryFrom<i64>>(number: i64, line: u32) -> T {
        match T::try_from(number) {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {number} does not fit here"),
        }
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

    /// Compares two values, of which neither may be NaN.
    pub fn order_any<T: PartialOrd>(left: &T, right: &T, line: u32) -> std::cmp::Ordering {
        match left.partial_cmp(right) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no place in an order"),
        }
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

    impl<K: Repr, V: Repr> Repr for carnelian_std::Dict<K, V> {
        fn write(&self, out: &mut String) {
            out.push('{');
            for (at, (key, value)) in self.iter().enumerate() {
                if at > 0 {
                    *out += ", ";
                }
                key.write(out);
                *out += ": ";
                value.write(out);
            }
            out.push('}');
        }
    }

    impl<T: Repr> Repr for carnelian_std::Set<T> {
        fn write(&self, out: &mut String) {
            if self.is_empty() {
                *out += "set()";
                return;
            }

            out.push('{');
            for (at, one) in self.iter().enumerate() {
                if at > 0 {
                    *out += ", ";
                }
                one.write(out);
            }
            out.push('}');
        }
    }

    macro_rules! sized {
        ($($ty:ty)*) => {$(
            impl Repr for $ty {
                fn write(&self, out: &mut String) {
                    *out += &self.to_string();
                }
            }
        )*};
    }

    sized! { i8 i16 i32 u8 u16 u32 u64 usize }

    impl Repr for f32 {
        fn write(&self, out: &mut String) {
            *out += &float_text(f64::from(*self));
        }
    }
}
