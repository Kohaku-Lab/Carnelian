// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Debug, Eq)]
pub struct Node {
    pub value: i64,
    pub next: Option<Box<Node>>,
}

impl Node {
    pub fn new(value: i64, next: Option<Box<Node>>) -> Self {
        Self { value, next }
    }

    pub fn append_tail(&mut self, value: i64) {
        let mut cur = self;
        while cur.next.is_some() {
            cur = cur.next.as_deref_mut().unwrap();
        }
        cur.next = Some(Box::new(Node::new(value, None)));
    }

    pub fn reverse_tail(&mut self) {
        let mut before: Option<Node> = None;
        while let Some(mut node) = self.next.take().map(|one| *one) {
            let rest = node.next.take().map(|one| *one);
            node.next = before.map(Box::new);
            before = Some(node);
            self.next = rest.map(Box::new);
        }
        self.next = before.map(Box::new);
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub head: Option<Node>,
    pub size: i64,
}

impl Chain {
    pub fn new(head: Option<Node>, size: i64) -> Self {
        Self { head, size }
    }

    pub fn push_front(&mut self, value: i64) {
        let prev = self.head.take();
        self.head = Some(Node::new(value, prev.map(Box::new)));
        self.size = (crn::int(self.size) + 1).at(27);
    }

    pub fn push_back(&mut self, value: i64) {
        let Some(head) = self.head.as_mut() else {
            self.head = Some(Node::new(value, None));
            self.size = (crn::int(self.size) + 1).at(32);
            return;
        };
        let mut cur = head;
        while cur.next.is_some() {
            cur = cur.next.as_deref_mut().unwrap();
        }
        cur.next = Some(Box::new(Node::new(value, None)));
        self.size = (crn::int(self.size) + 1).at(38);
    }

    pub fn turn_local(&mut self) {
        let mut before: Option<Node> = None;
        let mut at = self.head.take();
        while let Some(mut node) = at.take() {
            let after = node.next.take().map(|one| *one);
            node.next = before.map(Box::new);
            before = Some(node);
            at = after;
        }
        self.head = before;
    }

    pub fn turn_field(&mut self) {
        let mut before: Option<Node> = None;
        while let Some(mut node) = self.head.take() {
            let rest = node.next.take().map(|one| *one);
            node.next = before.map(Box::new);
            before = Some(node);
            self.head = rest;
        }
        self.head = before;
    }

    pub fn remove_even(&mut self) -> i64 {
        let mut kept: Option<Node> = None;
        let mut removed = 0;
        while let Some(mut node) = self.head.take() {
            let rest = node.next.take().map(|one| *one);
            if (crn::int(node.value) % 2).at(64) != 0 {
                node.next = kept.map(Box::new);
                kept = Some(node);
            } else {
                removed = (crn::int(removed) + 1).at(68);
            }
            self.head = rest;
        }
        self.head = kept;
        removed
    }

    pub fn partition(&mut self, pivot: i64) -> Option<Node> {
        let mut small: Option<Node> = None;
        let mut large: Option<Node> = None;
        let mut at = self.head.take();
        while let Some(mut node) = at.take() {
            let after = node.next.take().map(|one| *one);
            if node.value < pivot {
                node.next = small.map(Box::new);
                small = Some(node);
            } else {
                node.next = large.map(Box::new);
                large = Some(node);
            }
            at = after;
        }
        self.head = small;
        large
    }

    pub fn first(&self) -> i64 {
        let Some(head) = self.head.as_ref() else {
            return -1;
        };
        head.value
    }

    pub fn last(&self) -> i64 {
        let Some(head) = self.head.as_ref() else {
            return -1;
        };
        let mut cur = head;
        while cur.next.is_some() {
            cur = cur.next.as_deref().unwrap();
        }
        cur.value
    }
}

impl Default for Chain {
    fn default() -> Self {
        Self::new(None, 0)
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

    pub fn insert(&mut self, value: i64) {
        let mut cur = self;
        loop {
            if value < cur.value {
                if cur.left.is_none() {
                    cur.left = Some(Box::new(Tree::new(value, None, None)));
                    return;
                }
                cur = cur.left.as_deref_mut().unwrap();
            } else {
                if cur.right.is_none() {
                    cur.right = Some(Box::new(Tree::new(value, None, None)));
                    return;
                }
                cur = cur.right.as_deref_mut().unwrap();
            }
        }
    }

    pub fn leftmost(&self) -> i64 {
        let mut cur = self;
        while cur.left.is_some() {
            cur = cur.left.as_deref().unwrap();
        }
        cur.value
    }

    pub fn rightmost(&self) -> i64 {
        let mut cur = self;
        while cur.right.is_some() {
            cur = cur.right.as_deref().unwrap();
        }
        cur.value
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

pub fn reverse_built(n: i64) -> Option<Node> {
    let mut head: Option<Node> = None;
    for i in 0..n {
        let prev = head.take();
        head = Some(Node::new(i, prev.map(Box::new)));
    }
    let mut before: Option<Node> = None;
    while let Some(mut node) = head.take() {
        let rest = node.next.take().map(|one| *one);
        node.next = before.map(Box::new);
        before = Some(node);
        head = rest;
    }
    before
}

pub fn parted(head: Option<Node>, pivot: i64) -> (Option<Node>, Option<Node>) {
    let mut small: Option<Node> = None;
    let mut large: Option<Node> = None;
    let mut at = head;
    while let Some(mut node) = at.take() {
        let rest = node.next.take().map(|one| *one);
        if node.value < pivot {
            node.next = small.map(Box::new);
            small = Some(node);
        } else {
            node.next = large.map(Box::new);
            large = Some(node);
        }
        at = rest;
    }
    (small, large)
}

pub fn main() {
    let mut empty = Chain::new(None, 0);
    empty.turn_local();
    empty.turn_field();
    println!("{} {}", empty.first(), crn::bool_text(reverse_built(0).is_none()));
    let mut chain = Chain::new(None, 0);
    for i in 0..100000_i64 {
        chain.push_front(i);
    }
    chain.turn_local();
    println!("{} {} {}", chain.size, chain.first(), chain.last());
    chain.turn_field();
    println!("{} {}", chain.first(), chain.last());
    let dropped = chain.remove_even();
    println!("{dropped} {} {}", chain.first(), chain.last());
    let mut part = Chain::new(None, 0);
    for &v in &vec![5, 1, 8, 2] {
        part.push_back(v);
    }
    let big = part.partition(5);
    println!("{} {}", part.first(), crn::bool_text(big.is_some()));
    let (lo, hi) = parted(Some(Node::new(5, Some(Box::new(Node::new(1, Some(Box::new(Node::new(8, Some(Box::new(Node::new(2, None))))))))))), 5);
    println!("{} {}", crn::bool_text(lo.is_some()), crn::bool_text(hi.is_some()));
    let mut small = Chain::new(None, 0);
    small.push_back(1);
    small.push_back(2);
    small.push_back(3);
    small.turn_local();
    println!("{} {} {}", small.size, small.first(), small.last());
    let mut head = reverse_built(3);
    if head.is_some() {
        head.as_mut().unwrap().append_tail(4);
        head.as_mut().unwrap().reverse_tail();
        println!("{} {}", head.as_ref().unwrap().value, crn::bool_text(head.as_ref().unwrap().next.is_some()));
    }
    let mut tree = Tree::new(5, None, None);
    for &v in &vec![3, 7, 1, 9, 4] {
        tree.insert(v);
    }
    println!("{} {}", tree.leftmost(), tree.rightmost());
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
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
}
