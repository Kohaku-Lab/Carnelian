// Made by Carnelian from main.crn. Change that file, not this one.

//! Narrowing fields checked for None produces idiomatic if let / let ... else.

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub tags: crn::Shared<Vec<String>>,
}

pub type ItemRef = crn::Ref<Item>;

impl Item {
    pub fn new(name: String, tags: crn::Shared<Vec<String>>) -> Self {
        Self { name, tags }
    }
}

impl ItemRef {
    pub fn new(name: String, tags: crn::Shared<Vec<String>>) -> Self {
        Item::new(name, tags).into()
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Box_ {
    pub head: Option<ItemRef>,
    pub size: i64,
}

pub type BoxRef = crn::Ref<Box_>;

impl Box_ {
    pub fn new(head: Option<ItemRef>, size: i64) -> Self {
        Self { head, size }
    }
}

impl BoxRef {
    pub fn new(head: Option<ItemRef>, size: i64) -> Self {
        Box_::new(head, size).into()
    }

    pub fn label(&self) -> String {
        if self.borrow().head.is_some() {
            let self_ = self.borrow();
            let t4: &ItemRef = self_.head.as_ref().unwrap_or_else(|| crn::nothing(15));
            let t4 = t4.borrow();
            return t4.name.clone();
        }
        "none".to_owned()
    }

    pub fn guard(&self) -> String {
        if self.borrow().head.is_none() {
            return "none".to_owned();
        }
        let self_ = self.borrow();
        let t5: &ItemRef = self_.head.as_ref().unwrap_or_else(|| crn::nothing(21));
        let t5 = t5.borrow();
        t5.name.clone()
    }

    pub fn branch(&self) -> String {
        if self.borrow().head.is_none() {
            "none".to_owned()
        } else {
            let self_ = self.borrow();
            let t5: &ItemRef = self_.head.as_ref().unwrap_or_else(|| crn::nothing(27));
            let t5 = t5.borrow();
            t5.name.clone()
        }
    }

    pub fn add_tag(&self, tag: &str) {
        if self.borrow().head.is_some() {
            {
                let size = &mut self.borrow_mut().size;
                *size = (crn::int(*size) + 1_i64).at(31);
            }
            let self_ = self.borrow();
            let t8: &ItemRef = self_.head.as_ref().unwrap_or_else(|| crn::nothing(32));
            let t8 = t8.borrow();
            t8.tags.borrow_mut().push(tag.to_owned());
        }
    }
}

impl Default for Box_ {
    fn default() -> Self {
        Self::new(None, 0)
    }
}

pub fn main() {
    let t2: Vec<String> = Vec::new();
    let r#box: BoxRef = BoxRef::new(Some(ItemRef::new("a".to_owned(), crn::shared(t2))), 0_i64);
    r#box.add_tag("x");
    let t8: String = r#box.label();
    let t9: String = r#box.guard();
    let t10: String = r#box.branch();
    let t11: i64 = r#box.borrow().size;
    println!("{} {} {} {}", t8, t9, t10, t11);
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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
    }
}
