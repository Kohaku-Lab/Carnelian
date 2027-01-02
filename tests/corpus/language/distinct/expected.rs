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

#[derive(Copy, Eq, Clone, Debug, PartialEq, Hash)]
pub enum Entry {
    Empty,
    Issued { number: EventNo },
}

impl crn::Repr for Entry {
    fn write(&self, out: &mut String) {
        match self {
            Self::Empty => *out += "Entry.Empty",
            Self::Issued { number } => {
                *out += "Entry.Issued(";
                *out += "number=";
                crn::Repr::write(number, out);
                *out += ")";
            }
        }
    }
}

#[derive(Copy, Default, Eq, Clone, Debug, PartialEq)]
pub struct Ticket {
    pub number: EventNo,
    pub count: Count,
}

pub type TicketRef = crn::Ref<Ticket>;

impl Ticket {
    pub fn new(number: EventNo, count: Count) -> Self {
        Self { number, count }
    }
}

impl TicketRef {
    pub fn new(number: EventNo, count: Count) -> Self {
        Ticket::new(number, count).into()
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Board {
    pub tickets: crn::Shared<Vec<TicketRef>>,
    pub status: Option<Entry>,
}

pub type BoardRef = crn::Ref<Board>;

impl Board {
    pub fn new(tickets: crn::Shared<Vec<TicketRef>>, status: Option<Entry>) -> Self {
        Self { tickets, status }
    }
}

impl BoardRef {
    pub fn new(tickets: crn::Shared<Vec<TicketRef>>, status: Option<Entry>) -> Self {
        Board::new(tickets, status).into()
    }
}

pub fn next_ticket(ticket: &TicketRef) -> TicketRef {
    let number: EventNo = ticket.borrow().number;
    let event_no: EventNo = EventNo(crn::fit::<u64>((crn::int(crn::count(number.0, 28)) + 1_i64).at(28), 28));
    let count: Count = ticket.borrow().count;
    TicketRef::from(Ticket::new(event_no, count))
}

pub fn serial(entry: Entry) -> EventNo {
    match &entry {
        Entry::Issued { number: part2 } => {
            let number: EventNo = *part2;
            number
        }
        Entry::Empty => EventNo(0_u64),
    }
}

pub fn main() {
    let number: EventNo = EventNo(5_u64);
    let ticket: TicketRef = TicketRef::new(number, Count(2_i64));
    let mut board: Board = Board::new(crn::shared(vec![ticket.clone()]), Some(Entry::Empty));
    board.status = Some(Entry::Issued { number: ticket.borrow().number });
    let left: Entry = board.status.unwrap_or_else(|| crn::nothing(44));
    let right: Entry = Entry::Empty;
    assert!(
        left != right,
        "main.crn:44: assert board.status != Entry.Empty\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let ticket_number: EventNo = ticket.borrow().number;
    let serial: EventNo = serial(Entry::Issued { number: ticket_number });
    assert!(
        serial == number,
        "main.crn:45: assert serial(Entry.Issued(ticket.number)) == number\n  left = {}, right = {}",
        crn::repr(&serial),
        crn::repr(&number),
    );
    let next_ticket_number: EventNo = next_ticket(&ticket).borrow().number;
    assert!(
        number < next_ticket_number,
        "main.crn:46: assert number < next_ticket(ticket).number\n  left = {}, right = {}",
        crn::repr(&number),
        crn::repr(&next_ticket_number),
    );
    assert!(
        EventNo(5_u64) == number && number.0 == 5_u64,
        "main.crn:47: assert EventNo(5) == number and int(number) == 5",
    );
    let text: String = number.to_string();
    let count: Count = ticket.borrow().count;
    let items: Vec<EventNo> = vec![number];
    println!("{} {} {} {}", number, text, count, crn::repr(&items));
    let names: carnelian_std::Dict<EventNo, Label> = carnelian_std::Dict::from([(number, Label("open".to_owned()))]);
    let left = crn::entry(&names, &number, 50);
    let right: Label = Label("open".to_owned());
    assert!(
        left == &right,
        "main.crn:50: assert names[number] == Label(\"open\")\n  left = {}, right = {}",
        crn::repr(left),
        crn::repr(&right),
    );
    assert!(
        crn::hash::<str>(&crn::entry(&names, &number, 51).0) == crn::hash::<str>("open") && crn::hash(&number.0) == crn::hash(&5_i64),
        "main.crn:51: assert hash(names[number]) == hash(\"open\") and hash(number) == hash(5)",
    );
    let name = crn::entry(&names, &number, 52);
    let text: String = crn::entry(&names, &number, 52).to_string();
    println!("{} {} {}", crn::repr(&names), name, text);
    let left: Label = Label("a".to_owned());
    let right: Label = Label("b".to_owned());
    assert!(
        left < right,
        "main.crn:53: assert Label(\"a\") < Label(\"b\")\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let item: EventNo = EventNo(5_u64);
    assert!(
        carnelian_std::Set::from([number]).contains(&item),
        "main.crn:54: assert EventNo(5) in {{number}}",
    );
    let left: f32 = Level(crn::fit_float(1.5, 55)).0;
    let right: f32 = crn::fit_float(1.5, 55);
    assert!(
        left == right,
        "main.crn:55: assert float(Level(1.5)) == 1.5\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    println!("{} {} {}", Reading(3.0_f64), Level(crn::fit_float(1.25, 56)), crn::float_text(Reading(3.0_f64).0));
    let mut items: Vec<EventNo> = vec![EventNo(7_u64), number].to_vec();
    items.sort();
    println!("{}", crn::repr(&items));
    let mut items: Vec<Reading> = vec![Reading(7.0_f64), Reading(4.0_f64)].to_vec();
    items.sort_by(|a, b| crn::order_any(a, b, 58));
    println!("{}", crn::repr(&items));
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

    /// A finite number must stay finite when stored in thirty-two bits.
    pub fn fit_float(number: f64, line: u32) -> f32 {
        let stored = number as f32;
        if number.is_finite() && !stored.is_finite() {
            panic!("main.crn:{line}: {number} does not fit into f32");
        }
        stored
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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
    }

    /// Compares two values, of which neither may be NaN.
    pub fn order_any<T: PartialOrd + ?Sized>(left: &T, right: &T, line: u32) -> std::cmp::Ordering {
        match left.partial_cmp(right) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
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

    impl<T: Repr + ?Sized> Repr for &T {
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

    impl Repr for f64 {
        fn write(&self, out: &mut String) {
            *out += &float_text(*self);
        }
    }

    impl Repr for f32 {
        fn write(&self, out: &mut String) {
            *out += &float_text(f64::from(*self));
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
}
