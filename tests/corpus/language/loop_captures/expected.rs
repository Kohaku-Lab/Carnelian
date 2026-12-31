// Made by Carnelian from main.crn. Change that file, not this one.

//! Every loop iteration has its own bindings for the callbacks it makes.

pub fn late() -> Vec<std::rc::Rc<dyn Fn(i64) -> i64>> {
    let mut t11: Vec<std::rc::Rc<dyn Fn(i64) -> i64>> = Vec::new();
    for i in 0_i64..3_i64 {
        let t10: std::rc::Rc<dyn Fn(i64) -> i64> = std::rc::Rc::new(move |x: i64| -> i64 {
            (crn::int(x) + i).at(5)
        });
        t11.push(t10);
    }
    t11
}

pub fn loop_local() {
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    for i in 0_i64..3_i64 {
        let n: i64 = (crn::int(i) * 2_i64).at(11);
        let t11: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
            n
        });
        fs.push(t11);
    }
    println!("{} {} {}", crn::item(&fs, 0, 13)(), crn::item(&fs, 1, 13)(), crn::item(&fs, 2, 13)());
}

pub fn while_local() {
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    let mut i: i64 = 0;
    while i < 3 {
        let n: i64 = (crn::int(i) * 2_i64).at(20);
        let t9: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
            n
        });
        fs.push(t9);
        i = (crn::int(i) + 1_i64).at(22);
    }
    println!("{} {} {}", crn::item(&fs, 0, 23)(), crn::item(&fs, 1, 23)(), crn::item(&fs, 2, 23)());
}

pub fn loop_def() {
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    for i in 0_i64..3_i64 {
        let n: i64 = (crn::int(i) * 2_i64).at(29);
        let give: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
            n
        });
        fs.push(give);
    }
    println!("{} {} {}", crn::item(&fs, 0, 35)(), crn::item(&fs, 1, 35)(), crn::item(&fs, 2, 35)());
}

pub fn loop_pair() {
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    for (i, word) in (0_i64..).zip(vec!["a".to_owned(), "bb".to_owned(), "ccc".to_owned()].iter().map(String::as_str)) {
        let a: i64 = word.chars().count() as i64;
        let b: i64 = i;
        let t26: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
            (crn::int((crn::int(a) * 10_i64).at(42)) + b).at(42)
        });
        fs.push(t26);
    }
    println!("{} {} {}", crn::item(&fs, 0, 43)(), crn::item(&fs, 1, 43)(), crn::item(&fs, 2, 43)());
}

pub fn nested() {
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    for i in 0_i64..3_i64 {
        let n: i64 = (crn::int(i) * 2_i64).at(49);
        for j in 0_i64..2_i64 {
            let t19: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
                (crn::int(n) + j).at(51)
            });
            fs.push(t19);
        }
    }
    let mut t20: Vec<i64> = Vec::new();
    let t21: Vec<std::rc::Rc<dyn Fn() -> i64>> = fs;
    for f in t21.iter() {
        t20.push(f());
    }
    println!("{}", crn::repr(&t20));
}

pub fn main() {
    loop_local();
    while_local();
    loop_def();
    loop_pair();
    nested();
    let mut t3: Vec<i64> = Vec::new();
    let t5: Vec<std::rc::Rc<dyn Fn(i64) -> i64>> = late();
    for f in t5.iter() {
        t3.push(f(1));
    }
    println!("{}", crn::repr(&t3));
    let mut fs: Vec<std::rc::Rc<dyn Fn() -> i64>> = Vec::new();
    for i in 0_i64..3_i64 {
        let t21: std::rc::Rc<dyn Fn() -> i64> = std::rc::Rc::new(move || -> i64 {
            i
        });
        fs.push(t21);
    }
    println!("{} {} {}", crn::item(&fs, 0, 65)(), crn::item(&fs, 1, 65)(), crn::item(&fs, 2, 65)());
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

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
