// Made by Carnelian from main.crn. Change that file, not this one.

//! Only omitted arguments and fields evaluate their defaults.

pub const LIMIT: i64 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i64,
}

impl Point {
    pub fn new(x: i64) -> Self {
        Self { x }
    }
}

impl Default for Point {
    fn default() -> Self {
        Self::new(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub at: Point,
    pub twice: i64,
}

impl Shape {
    pub fn new(at: Point, twice: i64) -> Self {
        Self { at, twice }
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self::new(shape_default_at(), shape_default_twice())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bag {
    pub items: Vec<i64>,
    pub deep: Vec<Vec<i64>>,
    pub more: Vec<Vec<i64>>,
}

impl Bag {
    pub fn new(items: Vec<i64>, deep: Vec<Vec<i64>>, more: Vec<Vec<i64>>) -> Self {
        Self { items, deep, more }
    }
}

impl Default for Bag {
    fn default() -> Self {
        Self::new(Vec::<i64>::new(), vec![Vec::<i64>::new()], vec![vec![1], vec![2]])
    }
}

pub fn moved(by: &Point) -> i64 {
    by.x
}

pub fn seen(x: i64) -> i64 {
    println!("{x}");
    x
}

pub fn total(a: i64, b: i64, c: i64) -> i64 {
    (crn::int(a) + b + c).at(25)
}

pub fn empty<T: Clone>() -> Vec<T> {
    Vec::<T>::new()
}

pub fn choose<T: Clone>(first: &T, rows: &[T]) -> T {
    if !rows.is_empty() {
        return crn::item(rows, 0, 34).clone();
    }
    first.clone()
}

pub fn main() {
    let mut first = Shape::new(shape_default_at(), shape_default_twice());
    let second = Shape::new(shape_default_at(), shape_default_twice());
    first.at.x = 4;
    println!("{} {} {} {}", first.at.x, second.at.x, second.twice, moved(&moved_default_by()));
    println!("{}", {
        let c = seen(9);
        let a_ = total_default_a();
        let b_ = total_default_b();
        total(a_, b_, c)
    });
    println!("{}", total(7, 8, total_default_c()));
    println!("{} {}", choose::<i64>(&7, &choose_default_rows()), choose(&"x".to_owned(), &choose_default_rows()));
    let mut bag = Bag::new(Vec::<i64>::new(), vec![Vec::<i64>::new()], vec![vec![1], vec![2]]);
    let other = Bag::new(Vec::<i64>::new(), vec![Vec::<i64>::new()], vec![vec![1], vec![2]]);
    bag.items.push(3);
    crn::item_mut(&mut bag.deep, 0, 50).push(4);
    crn::item_mut(&mut bag.more, 1, 51).push(5);
    println!("{} {} {}", crn::repr(&bag.items), crn::repr(&bag.deep), crn::repr(&bag.more));
    println!("{} {} {}", crn::repr(&other.items), crn::repr(&other.deep), crn::repr(&other.more));
    let mut a = same(&Vec::<i64>::new());
    let b = same(&Vec::<i64>::new());
    a.push(1);
    println!("{} {} {}", crn::repr(&a), crn::repr(&b), crn::repr(&same(&Vec::<i64>::new())));
}

pub fn same(xs: &[i64]) -> Vec<i64> {
    xs.to_vec()
}

pub fn shape_default_at() -> Point {
    Point::new(0)
}

pub fn shape_default_twice() -> i64 {
    (crn::int(LIMIT) * 2).at(12)
}

pub fn moved_default_by() -> Point {
    Point::new(1)
}

pub fn total_default_a() -> i64 {
    seen(1)
}

pub fn total_default_b() -> i64 {
    seen(2)
}

pub fn total_default_c() -> i64 {
    seen(3)
}

pub fn choose_default_rows<T: Clone>() -> Vec<T> {
    empty::<T>()
}

mod crn {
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

    /// An item to change, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item_mut<T>(all: &mut [T], at: i64, line: u32) -> &mut T {
        let len = all.len();
        let place = if at < 0 { at + len as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get_mut(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {len}"),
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
}
