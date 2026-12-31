// Made by Carnelian from main.crn. Change that file, not this one.

//! Only omitted arguments and fields evaluate their defaults.

pub const LIMIT: i64 = 3;

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Point {
    pub x: i64,
}

pub type PointRef = crn::Ref<Point>;

impl Point {
    pub fn new(x: i64) -> Self {
        Self { x }
    }
}

impl PointRef {
    pub fn new(x: i64) -> Self {
        Point::new(x).into()
    }
}

impl Default for Point {
    fn default() -> Self {
        Self::new(0)
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Shape {
    pub at: PointRef,
    pub twice: i64,
}

pub type ShapeRef = crn::Ref<Shape>;

impl Shape {
    pub fn new(at: PointRef, twice: i64) -> Self {
        Self { at, twice }
    }
}

impl ShapeRef {
    pub fn new(at: PointRef, twice: i64) -> Self {
        Shape::new(at, twice).into()
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self::new(shape_default_at(), shape_default_twice())
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Bag {
    pub items: crn::Shared<Vec<i64>>,
    pub deep: crn::Shared<Vec<crn::Shared<Vec<i64>>>>,
    pub more: crn::Shared<Vec<crn::Shared<Vec<i64>>>>,
}

pub type BagRef = crn::Ref<Bag>;

impl Bag {
    pub fn new(items: crn::Shared<Vec<i64>>, deep: crn::Shared<Vec<crn::Shared<Vec<i64>>>>, more: crn::Shared<Vec<crn::Shared<Vec<i64>>>>) -> Self {
        Self { items, deep, more }
    }
}

impl BagRef {
    pub fn new(items: crn::Shared<Vec<i64>>, deep: crn::Shared<Vec<crn::Shared<Vec<i64>>>>, more: crn::Shared<Vec<crn::Shared<Vec<i64>>>>) -> Self {
        Bag::new(items, deep, more).into()
    }
}

impl Default for Bag {
    fn default() -> Self {
        Self::new((|| -> crn::Shared<Vec<i64>> {
            let t0: Vec<i64> = Vec::new();
            crn::shared(t0)
        })(), bag_default_deep(), bag_default_more())
    }
}

pub fn moved(by: &PointRef) -> i64 {
    by.borrow().x
}

pub fn seen(x: i64) -> i64 {
    println!("{}", x);
    x
}

pub fn total(a: i64, b: i64, c: i64) -> i64 {
    (crn::int((crn::int(a) + b).at(25)) + c).at(25)
}

pub fn empty<T: Clone>() -> crn::Shared<Vec<T>> {
    let t0: Vec<T> = Vec::new();
    crn::shared(t0)
}

pub fn choose<T: Clone>(first: &T, rows: &crn::Shared<Vec<T>>) -> T {
    if !rows.borrow().is_empty() {
        return crn::item(&*rows.borrow(), 0, 34).clone();
    }
    first.clone()
}

pub fn main() {
    let first: Shape = Shape::new(shape_default_at(), shape_default_twice());
    let second: Shape = Shape::new(shape_default_at(), shape_default_twice());
    first.at.borrow_mut().x = 4;
    let t18: i64 = first.at.borrow().x;
    let t20: i64 = second.at.borrow().x;
    println!("{} {} {} {}", t18, t20, second.twice, moved(&moved_default_by()));
    let c: i64 = seen(9_i64);
    let a: i64 = total_default_a();
    let b: i64 = total_default_b();
    println!("{}", total(a, b, c));
    println!("{}", total(7_i64, 8_i64, total_default_c()));
    println!("{} {}", choose(&7_i64, &choose_default_rows()), choose(&"x".to_owned(), &choose_default_rows()).as_str());
    let t39: Vec<i64> = Vec::new();
    let t40: crn::Shared<Vec<crn::Shared<Vec<i64>>>> = bag_default_deep();
    let t41: crn::Shared<Vec<crn::Shared<Vec<i64>>>> = bag_default_more();
    let bag: Bag = Bag::new(crn::shared(t39), t40, t41);
    let t43: Vec<i64> = Vec::new();
    let t44: crn::Shared<Vec<crn::Shared<Vec<i64>>>> = bag_default_deep();
    let t45: crn::Shared<Vec<crn::Shared<Vec<i64>>>> = bag_default_more();
    let other: Bag = Bag::new(crn::shared(t43), t44, t45);
    bag.items.borrow_mut().push(3_i64);
    crn::item(&*bag.deep.borrow(), 0, 50).borrow_mut().push(4_i64);
    crn::item(&*bag.more.borrow(), 1, 51).borrow_mut().push(5_i64);
    let t57: &crn::Shared<Vec<i64>> = &bag.items;
    let t58: &crn::Shared<Vec<crn::Shared<Vec<i64>>>> = &bag.deep;
    let t59: &crn::Shared<Vec<crn::Shared<Vec<i64>>>> = &bag.more;
    println!("{} {} {}", crn::repr(t57), crn::repr(t58), crn::repr(t59));
    let t60: &crn::Shared<Vec<i64>> = &other.items;
    let t61: &crn::Shared<Vec<crn::Shared<Vec<i64>>>> = &other.deep;
    let t62: &crn::Shared<Vec<crn::Shared<Vec<i64>>>> = &other.more;
    println!("{} {} {}", crn::repr(t60), crn::repr(t61), crn::repr(t62));
    let a: crn::Shared<Vec<i64>> = same(&crn::shared(Vec::new()));
    let b: crn::Shared<Vec<i64>> = same(&crn::shared(Vec::new()));
    a.borrow_mut().push(1_i64);
    let t69: crn::Shared<Vec<i64>> = same(&crn::shared(Vec::new()));
    println!("{} {} {}", crn::repr(&a), crn::repr(&b), crn::repr(&t69));
}

pub fn same(xs: &crn::Shared<Vec<i64>>) -> crn::Shared<Vec<i64>> {
    xs.clone()
}

pub fn shape_default_at() -> PointRef {
    PointRef::from(Point::new(0_i64))
}

pub fn shape_default_twice() -> i64 {
    (crn::int(LIMIT) * 2_i64).at(12)
}

pub fn moved_default_by() -> PointRef {
    PointRef::from(Point::new(1_i64))
}

pub fn total_default_a() -> i64 {
    seen(1_i64)
}

pub fn total_default_b() -> i64 {
    seen(2_i64)
}

pub fn total_default_c() -> i64 {
    seen(3_i64)
}

pub fn choose_default_rows<T: Clone>() -> crn::Shared<Vec<T>> {
    empty::<T>()
}

pub fn bag_default_deep() -> crn::Shared<Vec<crn::Shared<Vec<i64>>>> {
    let t0: Vec<i64> = Vec::new();
    crn::shared(vec![crn::shared(t0)])
}

pub fn bag_default_more() -> crn::Shared<Vec<crn::Shared<Vec<i64>>>> {
    let t1: Vec<i64> = vec![1];
    let t3: Vec<i64> = vec![2];
    crn::shared(vec![crn::shared(t1), crn::shared(t3)])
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
}
