// Made by Carnelian from main.crn. Change that file, not this one.

//! Deep chains and trees use iterative destruction, independent copying, and equality.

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

    pub fn append_end(&self, value: i64) {
        if self.borrow().next.is_none() {
            self.borrow_mut().next = Some(NodeRef::new(value, None));
        } else {
            let t7: NodeRef = self.borrow().next.clone().unwrap_or_else(|| crn::nothing(12));
            t7.append_end(value);
        }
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

impl crn::Repr for NodeRef {
    fn write(&self, out: &mut String) {
        carnelian_std::Once::write_at(crn::place(self), "...", out, |out| {
            crn::Repr::write(&*self.borrow(), out);
        });
    }
}

impl carnelian_std::Apart for Node {
    const GOES_ROUND: bool = true;

    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            value: carnelian_std::Apart::apart_in(&self.value, copies),
            next: carnelian_std::Apart::apart_in(&self.next, copies),
        }
    }

    fn begin(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            value: carnelian_std::Apart::begin(&self.value, copies),
            next: carnelian_std::Apart::begin(&self.next, copies),
        }
    }

    fn finish(&self, copies: &mut carnelian_std::Copies) -> impl FnOnce(&mut Self) {
        let made0 = carnelian_std::Apart::rest(&self.next, copies);
        move |copy| {
            if let Some(made) = made0 {
                copy.next = made;
            }
        }
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct LinkedList {
    pub head: Option<NodeRef>,
}

pub type LinkedListRef = crn::Ref<LinkedList>;

impl LinkedList {
    pub fn new(head: Option<NodeRef>) -> Self {
        Self { head }
    }
}

impl LinkedListRef {
    pub fn new(head: Option<NodeRef>) -> Self {
        LinkedList::new(head).into()
    }

    pub fn push_front(&self, value: i64) {
        let self_ = self.borrow();
        let t3: NodeRef = NodeRef::new(value, self_.head.clone());
        drop(self_);
        self.borrow_mut().head = Some(t3);
    }

    pub fn pop_front(&self) -> Option<i64> {
        let self_ = self.borrow();
        let Some(t6) = &self_.head else {
            return None;
        };
        let val: i64 = t6.borrow().value;
        drop(self_);
        let t8: Option<NodeRef> = self.borrow().head.clone();
        let t9: &NodeRef = t8.as_ref().unwrap_or_else(|| crn::nothing(25));
        let t9 = t9.borrow();
        self.borrow_mut().head = t9.next.clone();
        drop(t9);
        Some(val)
    }

    pub fn total(&self) -> i64 {
        let mut out: i64 = 0;
        let mut cur: Option<NodeRef> = self.borrow().head.clone();
        while let Some(found) = cur.as_ref() {
            let t7: i64 = found.borrow().value;
            out = (crn::int(out) + t7).at(32);
            let t9: NodeRef = found.clone();
            let t9 = t9.borrow();
            cur = t9.next.clone();
        }
        out
    }
}

impl Default for LinkedList {
    fn default() -> Self {
        Self::new(None)
    }
}

impl carnelian_std::Apart for LinkedList {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            head: carnelian_std::Apart::apart_in(&self.head, copies),
        }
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

impl carnelian_std::Apart for Tree {
    const GOES_ROUND: bool = true;

    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            value: carnelian_std::Apart::apart_in(&self.value, copies),
            left: carnelian_std::Apart::apart_in(&self.left, copies),
            right: carnelian_std::Apart::apart_in(&self.right, copies),
        }
    }

    fn begin(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            value: carnelian_std::Apart::begin(&self.value, copies),
            left: carnelian_std::Apart::begin(&self.left, copies),
            right: carnelian_std::Apart::begin(&self.right, copies),
        }
    }

    fn finish(&self, copies: &mut carnelian_std::Copies) -> impl FnOnce(&mut Self) {
        let made0 = carnelian_std::Apart::rest(&self.left, copies);
        let made1 = carnelian_std::Apart::rest(&self.right, copies);
        move |copy| {
            if let Some(made) = made0 {
                copy.left = made;
            }
            if let Some(made) = made1 {
                copy.right = made;
            }
        }
    }
}

pub fn build_skewed(n: i64) -> Option<TreeRef> {
    let mut cur: Option<TreeRef> = None;
    for i in 0_i64..n {
        cur = Some(TreeRef::from(Tree::new(i, cur, None)));
    }
    cur
}

pub fn main() {
    let items: LinkedListRef = LinkedListRef::new(None);
    for i in 0_i64..100000_i64 {
        items.push_front(i);
    }
    let copy: LinkedListRef = LinkedListRef::from(carnelian_std::Apart::apart(&*items.borrow()));
    let same: bool = items == copy;
    let first: Option<i64> = items.pop_front();
    let t18: i64 = copy.total();
    let t19: bool = items == copy;
    println!("{} {} {} {}", t18, crn::bool_text(same), crn::repr(&first), crn::bool_text(t19));
    let skewed: Option<TreeRef> = build_skewed(20000_i64);
    let skewed_copy: Option<TreeRef> = carnelian_std::Apart::apart(&skewed);
    let small: NodeRef = NodeRef::new(1_i64, None);
    small.append_end(2);
    println!("{} {}", crn::bool_text(skewed == skewed_copy), crn::repr(&small));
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

    impl<T: carnelian_std::Apart> carnelian_std::Apart for Ref<T> {
        const GOES_ROUND: bool = T::GOES_ROUND;

        /// A handle to the copy, which other handles may have by now.
        fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Pointer for Ref<T> {
        type Inside = T;

        /// A handle to a new object.
        fn begun(data: T) -> Self { Self::from(data) }

        /// The number of handles.
        fn names(&self) -> usize { carnelian_std::Pointer::names(&self.0) }

        /// Look at the data.
        fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
            carnelian_std::Pointer::look(&self.0, with)
        }

        /// Change the data.
        fn change(&self, with: impl FnOnce(&mut T)) {
            carnelian_std::Pointer::change(&self.0, with)
        }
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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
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

    impl<T: Repr> Repr for Option<T> {
        fn write(&self, out: &mut String) {
            match self {
                Some(one) => one.write(out),
                None => *out += "None",
            }
        }
    }
}
