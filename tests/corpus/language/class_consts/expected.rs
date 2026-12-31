// Made by Carnelian from main.crn. Change that file, not this one.

//! Class-body constant scope rules that intentionally go beyond Python's quirks.

pub const A: i64 = 1;

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Base {
}

pub type BaseRef = crn::Ref<Base>;

impl Base {
    pub fn new() -> Self {
        Self {}
    }
}

impl BaseRef {
    pub fn new() -> Self {
        Base::new().into()
    }
    pub const A: i64 = 2;

    pub const B: i64 = 6;

    #[allow(non_snake_case)]
    pub fn TAGS() -> crn::Shared<Vec<String>> {
        std::thread_local! {
            static VALUE: std::mem::ManuallyDrop<crn::Shared<Vec<String>>> = {
                {
                    static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

                    let here = std::thread::current().id();
                    if *OWNER.get_or_init(|| here) != here {
                        panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
                    }
                }
                std::mem::ManuallyDrop::new(crn::shared(vec!["a".to_owned(), "b".to_owned()]))
            };
        }
        VALUE.with(|value| <crn::Shared<Vec<String>>>::clone(value))
    }

}

impl Default for Base {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Child {
    pub(crate) base: Base,
    pub n: i64,
}

pub type ChildRef = crn::Ref<Child>;

impl Child {
    pub fn new(n: i64) -> Self {
        Self { base: Base {}, n }
    }
}

impl ChildRef {
    pub fn new(n: i64) -> Self {
        Child::new(n).into()
    }
    pub const A: i64 = BaseRef::A;

    pub const B: i64 = BaseRef::B;

    #[allow(non_snake_case)]
    pub fn TAGS() -> crn::Shared<Vec<String>> {
        BaseRef::TAGS()
    }

    pub const DOUBLE: i64 = 4;


    pub fn more(&self, x: i64) -> (i64, i64, i64) {
        (x, A, ChildRef::A)
    }
}

impl Default for Child {
    fn default() -> Self {
        Self::new(child_default_n())
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Grandchild {
    pub(crate) child: Child,
}

pub type GrandchildRef = crn::Ref<Grandchild>;

impl Grandchild {
    pub fn new(n: i64) -> Self {
        Self { child: Child { base: Base {}, n } }
    }
}

impl GrandchildRef {
    pub fn new(n: i64) -> Self {
        Grandchild::new(n).into()
    }
    pub const DOUBLE: i64 = ChildRef::DOUBLE;

    pub const B: i64 = ChildRef::B;

    #[allow(non_snake_case)]
    pub fn TAGS() -> crn::Shared<Vec<String>> {
        ChildRef::TAGS()
    }

    pub const A: i64 = 5;


    #[allow(dead_code)]
    pub fn more(&self, x: i64) -> (i64, i64, i64) {
        (x, A, GrandchildRef::A)
    }
}

impl Default for Grandchild {
    fn default() -> Self {
        Self::new(child_default_n())
    }
}

#[cfg(test)]
#[test]
pub fn test_class_body_const_scope() {
    let left: i64 = BaseRef::B;
    let right: i64 = 6;
    assert!(
        left == right,
        "main.crn:25: assert Base.B == 6\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let left: i64 = ChildRef::A;
    let right: i64 = 2;
    assert!(
        left == right,
        "main.crn:26: assert Child.A == 2\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let left: i64 = ChildRef::DOUBLE;
    let right: i64 = 4;
    assert!(
        left == right,
        "main.crn:27: assert Child.DOUBLE == 4\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let tags: crn::Shared<Vec<String>> = ChildRef::TAGS();
    let items: Vec<String> = vec!["a".to_owned(), "b".to_owned()];
    assert!(
        *tags.borrow() == items,
        "main.crn:28: assert Child.TAGS == [\"a\", \"b\"]\n  left = {}, right = {}",
        crn::repr(&tags),
        crn::repr(&items),
    );
    let child: ChildRef = ChildRef::new(child_default_n());
    let left: i64 = child.borrow().n;
    let right: i64 = 2;
    assert!(
        left == right,
        "main.crn:30: assert child.n == 2\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let left: (i64, i64, i64) = child.more(child_more_default_x());
    let right: (i64, i64, i64) = (2, 1, 2);
    assert!(
        left == right,
        "main.crn:31: assert child.more() == (2, 1, 2)\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let left: i64 = Grandchild::new(child_default_n()).child.n;
    let right: i64 = 2;
    assert!(
        left == right,
        "main.crn:32: assert Grandchild().n == 2\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
    let left: (i64, i64, i64) = GrandchildRef::new(child_default_n()).more(child_more_default_x());
    let right: (i64, i64, i64) = (2, 1, 5);
    assert!(
        left == right,
        "main.crn:33: assert Grandchild().more() == (2, 1, 5)\n  left = {}, right = {}",
        crn::repr(&left),
        crn::repr(&right),
    );
}

pub fn child_default_n() -> i64 {
    ChildRef::A
}

pub fn child_more_default_x() -> i64 {
    ChildRef::A
}

#[allow(dead_code)]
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
}
