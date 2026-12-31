// Made by Carnelian from main.crn. Change that file, not this one.

#[allow(unused_imports)]
use carnelian_std::own::At as _;

#[derive(Eq, Clone, Debug)]
pub struct Node {
    pub value: i64,
    pub next: Option<NodeRef>,
}

pub type NodeRef = crn::Ref<Node>;

impl Node {
    pub fn new(value: i64, next: Option<NodeRef>) -> Self {
        Self { value, next }
    }
}

impl NodeRef {
    pub fn new(value: i64, next: Option<NodeRef>) -> Self {
        Node::new(value, next).into()
    }

    pub fn append_tail(&self, value: i64) {
        let mut cur: NodeRef = self.clone();
        while cur.borrow().next.is_some() {
            let t5: NodeRef = cur.borrow().next.clone().unwrap_or_else(|| crn::nothing(8));
            cur = t5;
        }
        let t7: Option<NodeRef> = None;
        cur.borrow_mut().next = Some(NodeRef::new(value, t7));
    }

    pub fn reverse_tail(&self) {
        let mut before: Option<NodeRef> = None;
        while self.borrow().next.is_some() {
            let t7: NodeRef = self.borrow().next.clone().unwrap_or_else(|| crn::nothing(14));
            let rest: Option<NodeRef> = t7.borrow().next.clone();
            let t9: NodeRef = self.borrow().next.clone().unwrap_or_else(|| crn::nothing(15));
            t9.borrow_mut().next = before;
            before = Some(self.borrow().next.as_ref().unwrap_or_else(|| crn::nothing(16)).clone());
            self.borrow_mut().next = rest;
        }
        self.borrow_mut().next = before;
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        let mut next = self.next.take();
        while let Some(child) = next {
            next = crn::alone(child.0).and_then(|mut data| data.next.take());
        }
    }
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        let mut work = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut compare = |x: &Self, y: &Self, work: &mut Vec<_>| {
            if x.value != y.value { return false; }
            match (&x.next, &y.next) {
                (Some(a), Some(b)) => {
                    if seen.insert((crn::place(&a.0), crn::place(&b.0))) {
                        work.push((a.0.clone(), b.0.clone()));
                    }
                }
                (None, None) => (),
                _ => return false,
            }
            true
        };
        if !compare(self, other, &mut work) { return false; }
        while let Some((a, b)) = work.pop() {
            if !compare(&a.borrow(), &b.borrow(), &mut work) { return false; }
        }
        true
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Chain {
    pub head: Option<NodeRef>,
    pub size: i64,
}

pub type ChainRef = crn::Ref<Chain>;

impl Chain {
    pub fn new(head: Option<NodeRef>, size: i64) -> Self {
        Self { head, size }
    }
}

impl ChainRef {
    pub fn new(head: Option<NodeRef>, size: i64) -> Self {
        Chain::new(head, size).into()
    }

    pub fn push_front(&self, value: i64) {
        let self_ = self.borrow();
        let t4: NodeRef = NodeRef::new(value, self_.head.clone());
        drop(self_);
        self.borrow_mut().head = Some(t4);
        {
            let size = &mut self.borrow_mut().size;
            *size = (crn::int(*size) + 1_i64).at(27);
        }
    }

    pub fn push_back(&self, value: i64) {
        if self.borrow().head.is_none() {
            let t7: Option<NodeRef> = None;
            self.borrow_mut().head = Some(NodeRef::new(value, t7));
            {
                let size = &mut self.borrow_mut().size;
                *size = (crn::int(*size) + 1_i64).at(32);
            }
            return;
        }
        let mut cur: NodeRef = self.borrow().head.clone().unwrap_or_else(|| crn::nothing(34));
        while cur.borrow().next.is_some() {
            let t16: NodeRef = cur.borrow().next.clone().unwrap_or_else(|| crn::nothing(36));
            cur = t16;
        }
        let t18: Option<NodeRef> = None;
        cur.borrow_mut().next = Some(NodeRef::new(value, t18));
        {
            let size = &mut self.borrow_mut().size;
            *size = (crn::int(*size) + 1_i64).at(38);
        }
    }

    pub fn turn_local(&self) {
        let mut before: Option<NodeRef> = None;
        let mut at: Option<NodeRef> = self.borrow().head.clone();
        while at.is_some() {
            let t7: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(44)).clone();
            let after: Option<NodeRef> = t7.borrow().next.clone();
            let t9: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(45)).clone();
            t9.borrow_mut().next = before;
            let t10: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(46));
            before = Some(t10.clone());
            at = after;
        }
        self.borrow_mut().head = before;
    }

    pub fn turn_field(&self) {
        let mut before: Option<NodeRef> = None;
        while self.borrow().head.is_some() {
            let t7: NodeRef = self.borrow().head.clone().unwrap_or_else(|| crn::nothing(53));
            let rest: Option<NodeRef> = t7.borrow().next.clone();
            let t10: NodeRef = self.borrow().head.as_ref().unwrap_or_else(|| crn::nothing(54)).clone();
            t10.borrow_mut().next = before;
            before = Some(self.borrow().head.as_ref().unwrap_or_else(|| crn::nothing(55)).clone());
            self.borrow_mut().head = rest;
        }
        self.borrow_mut().head = before;
    }

    pub fn remove_even(&self) -> i64 {
        let mut kept: Option<NodeRef> = None;
        let mut removed: i64 = 0;
        while self.borrow().head.is_some() {
            let t9: NodeRef = self.borrow().head.clone().unwrap_or_else(|| crn::nothing(63));
            let rest: Option<NodeRef> = t9.borrow().next.clone();
            let self_ = self.borrow();
            let t12: &NodeRef = self_.head.as_ref().unwrap_or_else(|| crn::nothing(64));
            let t13: i64 = t12.borrow().value;
            drop(self_);
            if (crn::int(t13) % 2_i64).at(64) != 0 {
                let t19: NodeRef = self.borrow().head.as_ref().unwrap_or_else(|| crn::nothing(65)).clone();
                t19.borrow_mut().next = kept;
                kept = Some(self.borrow().head.as_ref().unwrap_or_else(|| crn::nothing(66)).clone());
            } else {
                removed = (crn::int(removed) + 1_i64).at(68);
            }
            self.borrow_mut().head = rest;
        }
        self.borrow_mut().head = kept;
        removed
    }

    pub fn partition(&self, pivot: i64) -> Option<NodeRef> {
        let mut small: Option<NodeRef> = None;
        let mut large: Option<NodeRef> = None;
        let mut at: Option<NodeRef> = self.borrow().head.clone();
        while at.is_some() {
            let t10: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(78)).clone();
            let after: Option<NodeRef> = t10.borrow().next.clone();
            let t12: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(79));
            if t12.borrow().value < pivot {
                let t15: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(80)).clone();
                t15.borrow_mut().next = small;
                let t16: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(81));
                small = Some(t16.clone());
            } else {
                let t18: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(83)).clone();
                t18.borrow_mut().next = large;
                let t19: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(84));
                large = Some(t19.clone());
            }
            at = after;
        }
        self.borrow_mut().head = small;
        large
    }

    pub fn first(&self) -> i64 {
        if self.borrow().head.is_none() {
            return -1;
        }
        let self_ = self.borrow();
        let t5: &NodeRef = self_.head.as_ref().unwrap_or_else(|| crn::nothing(92));
        let t6: i64 = t5.borrow().value;
        drop(self_);
        t6
    }

    pub fn last(&self) -> i64 {
        if self.borrow().head.is_none() {
            return -1;
        }
        let mut cur: NodeRef = self.borrow().head.as_ref().unwrap_or_else(|| crn::nothing(97)).clone();
        while cur.borrow().next.is_some() {
            let t9: NodeRef = cur.borrow().next.clone().unwrap_or_else(|| crn::nothing(99));
            cur = t9;
        }
        return cur.borrow().value;
    }
}

impl Default for Chain {
    fn default() -> Self {
        Self::new(None, 0)
    }
}

#[derive(Eq, Clone, Debug)]
pub struct Tree {
    pub value: i64,
    pub left: Option<TreeRef>,
    pub right: Option<TreeRef>,
}

pub type TreeRef = crn::Ref<Tree>;

impl Tree {
    pub fn new(value: i64, left: Option<TreeRef>, right: Option<TreeRef>) -> Self {
        Self { value, left, right }
    }
}

impl TreeRef {
    pub fn new(value: i64, left: Option<TreeRef>, right: Option<TreeRef>) -> Self {
        Tree::new(value, left, right).into()
    }

    pub fn insert(&self, value: i64) {
        let mut cur: TreeRef = self.clone();
        loop {
            if value < cur.borrow().value {
                if cur.borrow().left.is_none() {
                    let t7: Option<TreeRef> = None;
                    let t8: Option<TreeRef> = None;
                    cur.borrow_mut().left = Some(TreeRef::new(value, t7, t8));
                    return;
                }
                let t11: TreeRef = cur.borrow().left.clone().unwrap_or_else(|| crn::nothing(144));
                cur = t11;
            } else {
                if cur.borrow().right.is_none() {
                    let t15: Option<TreeRef> = None;
                    let t16: Option<TreeRef> = None;
                    cur.borrow_mut().right = Some(TreeRef::new(value, t15, t16));
                    return;
                }
                let t19: TreeRef = cur.borrow().right.clone().unwrap_or_else(|| crn::nothing(149));
                cur = t19;
            }
        }
    }

    pub fn leftmost(&self) -> i64 {
        let mut cur: TreeRef = self.clone();
        while cur.borrow().left.is_some() {
            let t4: TreeRef = cur.borrow().left.clone().unwrap_or_else(|| crn::nothing(154));
            cur = t4;
        }
        return cur.borrow().value;
    }

    pub fn rightmost(&self) -> i64 {
        let mut cur: TreeRef = self.clone();
        while cur.borrow().right.is_some() {
            let t4: TreeRef = cur.borrow().right.clone().unwrap_or_else(|| crn::nothing(160));
            cur = t4;
        }
        return cur.borrow().value;
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let mut work = Vec::new();
        work.extend(self.left.take());
        work.extend(self.right.take());
        while let Some(child) = work.pop() {
            if let Some(mut data) = crn::alone(child.0) {
                work.extend(data.left.take());
                work.extend(data.right.take());
            }
        }
    }
}

impl PartialEq for Tree {
    fn eq(&self, other: &Self) -> bool {
        let mut work = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut compare = |x: &Self, y: &Self, work: &mut Vec<_>| {
            if x.value != y.value { return false; }
            match (&x.left, &y.left) {
                (Some(a), Some(b)) => {
                    if seen.insert((crn::place(&a.0), crn::place(&b.0))) {
                        work.push((a.0.clone(), b.0.clone()));
                    }
                }
                (None, None) => (),
                _ => return false,
            }
            match (&x.right, &y.right) {
                (Some(a), Some(b)) => {
                    if seen.insert((crn::place(&a.0), crn::place(&b.0))) {
                        work.push((a.0.clone(), b.0.clone()));
                    }
                }
                (None, None) => (),
                _ => return false,
            }
            true
        };
        if !compare(self, other, &mut work) { return false; }
        while let Some((a, b)) = work.pop() {
            if !compare(&a.borrow(), &b.borrow(), &mut work) { return false; }
        }
        true
    }
}

pub fn reverse_built(n: i64) -> Option<NodeRef> {
    let mut head: Option<NodeRef> = None;
    for i in 0_i64..n {
        head = Some(NodeRef::new(i, head));
    }
    let mut before: Option<NodeRef> = None;
    while head.is_some() {
        let t14: NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(109)).clone();
        let rest: Option<NodeRef> = t14.borrow().next.clone();
        let t16: NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(110)).clone();
        t16.borrow_mut().next = before;
        let t17: &NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(111));
        before = Some(t17.clone());
        head = rest;
    }
    before
}

pub fn parted(head: Option<Node>, pivot: i64) -> (Option<NodeRef>, Option<NodeRef>) {
    let head: Option<NodeRef> = head.map(|one| NodeRef::from(one));
    let mut small: Option<NodeRef> = None;
    let mut large: Option<NodeRef> = None;
    let mut at: Option<NodeRef> = head;
    while at.is_some() {
        let t11: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(121)).clone();
        let rest: Option<NodeRef> = t11.borrow().next.clone();
        let t13: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(122));
        if t13.borrow().value < pivot {
            let t16: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(123)).clone();
            t16.borrow_mut().next = small;
            let t17: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(124));
            small = Some(t17.clone());
        } else {
            let t19: NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(126)).clone();
            t19.borrow_mut().next = large;
            let t20: &NodeRef = at.as_ref().unwrap_or_else(|| crn::nothing(127));
            large = Some(t20.clone());
        }
        at = rest;
    }
    (small, large)
}

pub fn main() {
    let t13: Option<NodeRef> = None;
    let empty: ChainRef = ChainRef::new(t13, 0_i64);
    empty.turn_local();
    empty.turn_field();
    println!("{} {}", empty.first(), crn::bool_text(reverse_built(0_i64).is_none()));
    let t20: Option<NodeRef> = None;
    let chain: ChainRef = ChainRef::new(t20, 0_i64);
    for i in 0_i64..100000_i64 {
        chain.push_front(i);
    }
    chain.turn_local();
    let t28: i64 = chain.borrow().size;
    println!("{} {} {}", t28, chain.first(), chain.last());
    chain.turn_field();
    println!("{} {}", chain.first(), chain.last());
    let dropped: i64 = chain.remove_even();
    println!("{} {} {}", dropped, chain.first(), chain.last());
    let t36: Option<NodeRef> = None;
    let part: ChainRef = ChainRef::new(t36, 0_i64);
    for v in vec![5, 1, 8, 2].iter().copied() {
        part.push_back(v);
    }
    let big: Option<NodeRef> = part.partition(5);
    println!("{} {}", part.first(), crn::bool_text(big.is_some()));
    let t59: Option<NodeRef> = None;
    let t70: (Option<NodeRef>, Option<NodeRef>) = parted(Some(Node::new(5_i64, Some(NodeRef::new(1_i64, Some(NodeRef::new(8_i64, Some(NodeRef::new(2_i64, t59)))))))), 5_i64);
    let lo: &Option<NodeRef> = &t70.0;
    let hi: &Option<NodeRef> = &t70.1;
    let t73: bool = lo.is_some();
    let t74: bool = hi.is_some();
    println!("{} {}", crn::bool_text(t73), crn::bool_text(t74));
    let t75: Option<NodeRef> = None;
    let small: ChainRef = ChainRef::new(t75, 0_i64);
    small.push_back(1);
    small.push_back(2);
    small.push_back(3);
    small.turn_local();
    let t81: i64 = small.borrow().size;
    println!("{} {} {}", t81, small.first(), small.last());
    let head: Option<NodeRef> = reverse_built(3_i64);
    if head.is_some() {
        let t87: NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(200)).clone();
        t87.append_tail(4);
        let t89: NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(201)).clone();
        t89.reverse_tail();
        let t90: &NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(202));
        let t91: i64 = t90.borrow().value;
        let t92: &NodeRef = head.as_ref().unwrap_or_else(|| crn::nothing(202));
        let t94: bool = t92.borrow().next.is_some();
        println!("{} {}", t91, crn::bool_text(t94));
    }
    let t96: Option<TreeRef> = None;
    let t97: Option<TreeRef> = None;
    let tree: TreeRef = TreeRef::new(5_i64, t96, t97);
    for v in vec![3, 7, 1, 9, 4].iter().copied() {
        tree.insert(v);
    }
    println!("{} {}", tree.leftmost(), tree.rightmost());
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

    impl<T> From<Ref<T>> for Shared<T> {
        /// The shared pointer without the handle.
        fn from(object: Ref<T>) -> Self { object.0 }
    }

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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
    }
}
