// Made by Carnelian from main.crn. Change that file, not this one.

//! Recursive class fields box automatically and use iterative Drop, Clone, and PartialEq.

#[derive(Debug, Eq)]
pub struct Node {
    pub value: i64,
    pub next: Option<Box<Node>>,
}

impl Node {
    pub fn new(value: i64, next: Option<Box<Node>>) -> Self {
        Self { value, next }
    }

    pub fn append_end(&mut self, value: i64) {
        if let Some(next) = self.next.as_deref_mut() {
            next.append_end(value);
        } else {
            self.next = Some(Box::new(Node::new(value, None)));
        }
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        let mut next = self.next.take();
        while let Some(mut node) = next {
            next = node.next.take();
        }
    }
}

impl Clone for Node {
    fn clone(&self) -> Self {
        let mut head = Self { value: self.value, next: None };
        let mut tail = &mut head;
        let mut cur = self.next.as_deref();
        while let Some(node) = cur {
            tail.next = Some(Box::new(Self { value: node.value, next: None }));
            tail = tail.next.as_deref_mut().unwrap();
            cur = node.next.as_deref();
        }
        head
    }
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        let (mut a, mut b) = (Some(self), Some(other));
        while let (Some(x), Some(y)) = (a, b) {
            if x.value != y.value { return false; }
            a = x.next.as_deref();
            b = y.next.as_deref();
        }
        a.is_none() && b.is_none()
    }
}

impl crn::Repr for Node {
    fn write(&self, out: &mut String) {
        *out += "Node(";
        *out += "value=";
        crn::Repr::write(&self.value, out);
        *out += ", next=";
        crn::Repr::write(&self.next, out);
        *out += ")";
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedList {
    pub head: Option<Node>,
}

impl LinkedList {
    pub fn new(head: Option<Node>) -> Self {
        Self { head }
    }

    pub fn push_front(&mut self, value: i64) {
        let prev = self.head.take();
        self.head = Some(Node::new(value, prev.map(Box::new)));
    }

    pub fn pop_front(&mut self) -> Option<i64> {
        if self.head.is_none() {
            return None;
        }
        let val = self.head.as_ref().unwrap().value;
        self.head = self.head.as_mut().unwrap().next.take().map(|one| *one);
        Some(val)
    }

    pub fn total(&self) -> i64 {
        let mut out = 0;
        let mut cur = self.head.as_ref();
        while cur.is_some() {
            out = (crn::int(out) + cur.unwrap().value).at(32);
            cur = cur.unwrap().next.as_deref();
        }
        out
    }
}

impl Default for LinkedList {
    fn default() -> Self {
        Self::new(None)
    }
}

#[derive(Debug, Eq)]
pub struct Tree {
    pub value: i64,
    pub left: Option<Box<Tree>>,
    pub right: Option<Box<Tree>>,
}

impl Tree {
    pub fn new(value: i64, left: Option<Box<Tree>>, right: Option<Box<Tree>>) -> Self {
        Self { value, left, right }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        if let Some(one) = self.left.take() { stack.push(one); }
        if let Some(one) = self.right.take() { stack.push(one); }
        while let Some(mut node) = stack.pop() {
            if let Some(one) = node.left.take() { stack.push(one); }
            if let Some(one) = node.right.take() { stack.push(one); }
        }
    }
}

impl Clone for Tree {
    fn clone(&self) -> Self {
        let mut work = vec![(self, false)];
        let mut built: Vec<Self> = Vec::new();
        while let Some((node, ready)) = work.pop() {
            if ready {
                let left = node.left.as_ref().map(|_| Box::new(built.pop().unwrap()));
                let right = node.right.as_ref().map(|_| Box::new(built.pop().unwrap()));
                built.push(Self { value: node.value, left, right });
            } else {
                work.push((node, true));
                if let Some(one) = node.left.as_deref() { work.push((one, false)); }
                if let Some(one) = node.right.as_deref() { work.push((one, false)); }
            }
        }
        built.pop().unwrap()
    }
}

impl PartialEq for Tree {
    fn eq(&self, other: &Self) -> bool {
        let mut stack = vec![(self, other)];
        while let Some((x, y)) = stack.pop() {
            if x.value != y.value { return false; }
            match (x.left.as_deref(), y.left.as_deref()) {
                (Some(l), Some(r)) => stack.push((l, r)),
                (None, None) => {}
                _ => return false,
            }
            match (x.right.as_deref(), y.right.as_deref()) {
                (Some(l), Some(r)) => stack.push((l, r)),
                (None, None) => {}
                _ => return false,
            }
        }
        true
    }
}

pub fn build_skewed(n: i64) -> Option<Tree> {
    let mut cur: Option<Tree> = None;
    for i in 0..n {
        let prev = cur.take();
        cur = Some(Tree::new(i, prev.map(Box::new), None));
    }
    cur
}

pub fn main() {
    let mut items = LinkedList::new(None);
    for i in 0..100000_i64 {
        items.push_front(i);
    }
    let copy = items.clone();
    let same = &items == &copy;
    let first = items.pop_front();
    println!("{} {} {} {}", copy.total(), crn::bool_text(same), crn::repr(&first), crn::bool_text(&items == &copy));
    let skewed = build_skewed(20000);
    let skewed_copy = skewed.clone();
    let mut small = Node::new(1, None);
    small.append_end(2);
    println!("{} {}", crn::bool_text(skewed.as_ref() == skewed_copy.as_ref()), crn::repr(&small));
}

mod crn {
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
}
