// Made by Carnelian from main.crn. Change that file, not this one.

//! Narrowing fields checked for None produces idiomatic if let / let ... else.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub tags: Vec<String>,
}

impl Item {
    pub fn new(name: String, tags: Vec<String>) -> Self {
        Self { name, tags }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Box_ {
    pub head: Option<Item>,
    pub size: i64,
}

impl Box_ {
    pub fn new(head: Option<Item>, size: i64) -> Self {
        Self { head, size }
    }

    pub fn label(&self) -> String {
        if let Some(head) = self.head.as_ref() {
            return head.name.clone();
        }
        "none".to_owned()
    }

    pub fn guard(&self) -> String {
        let Some(head) = self.head.as_ref() else {
            return "none".to_owned();
        };
        head.name.clone()
    }

    pub fn branch(&self) -> String {
        if let Some(head) = self.head.as_ref() {
            head.name.clone()
        } else {
            "none".to_owned()
        }
    }

    pub fn add_tag(&mut self, tag: &str) {
        if let Some(head) = self.head.as_mut() {
            self.size = (crn::int(self.size) + 1).at(31);
            head.tags.push(tag.to_owned());
        }
    }
}

impl Default for Box_ {
    fn default() -> Self {
        Self::new(None, 0)
    }
}

pub fn main() {
    let mut r#box = Box_::new(Some(Item::new("a".to_owned(), Vec::<String>::new())), 0);
    r#box.add_tag("x");
    println!("{} {} {} {}", r#box.label(), r#box.guard(), r#box.branch(), r#box.size);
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
