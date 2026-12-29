// Made by Carnelian from main.crn. Change that file, not this one.

//! Values built from fields and defaults at module scope.

pub static CENTER: std::sync::LazyLock<Point> = std::sync::LazyLock::new(|| Point::new(3, 4));

pub static UP: std::sync::LazyLock<Point> = std::sync::LazyLock::new(|| Point::new(2, 7));

pub static ROAD: std::sync::LazyLock<Line> = std::sync::LazyLock::new(|| Line::new((*CENTER).clone(), Point::new(10, 20), "way".to_owned()));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

impl Point {
    pub fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }

    pub fn total(&self) -> i64 {
        (crn::int(self.x) + self.y).at(9)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub start: Point,
    pub end: Point,
    pub label: String,
}

impl Line {
    pub fn new(start: Point, end: Point, label: String) -> Self {
        Self { start, end, label }
    }
}

/// Reads immutable objects and changes a separate copy.
pub fn main() {
    println!("{} {}", (*CENTER).x, (*CENTER).y);
    println!("{} {}", (*UP).x, (*UP).y);
    println!("{} {}", (*ROAD).start.x, (*ROAD).end.y);
    println!("{}", (*ROAD).label);
    println!("{}", CENTER.total());
    let mut own = (*UP).clone();
    own.x = 100;
    println!("{} {}", own.total(), UP.total());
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
}
