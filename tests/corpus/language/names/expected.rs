// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug)]
pub struct OrderError {
    pub message: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl OrderError {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
        self
    }
}

impl std::fmt::Display for OrderError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "OrderError" } else { &self.message })
    }
}

impl std::error::Error for OrderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Clone, Debug)]
pub struct SoldOut {
    pub message: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl SoldOut {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
        self
    }
}

impl std::fmt::Display for SoldOut {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "SoldOut" } else { &self.message })
    }
}

impl std::error::Error for SoldOut {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct New {
    pub name: String,
}

pub type NewRef = crn::Ref<New>;

impl New {
    pub fn new(name: String) -> Self {
        Self { name }
    }
}

impl NewRef {
    pub fn new(name: String) -> Self {
        New::new(name).into()
    }

    pub fn new_(&self, r#where: &str) -> String {
        self.borrow().name.clone() + r#where
    }

    pub fn clone_(&self) -> String {
        self.borrow().name.clone()
    }
}

#[derive(Debug)]
pub enum OrderError_ {
    OrderError(OrderError),
    SoldOut(SoldOut),
}

impl std::fmt::Display for OrderError_ {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderError_::OrderError(error) => error.fmt(out),
            OrderError_::SoldOut(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for OrderError_ {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OrderError_::OrderError(error) => error.source(),
            OrderError_::SoldOut(error) => error.source(),
        }
    }
}

impl From<OrderError> for OrderError_ {
    fn from(error: OrderError) -> Self {
        OrderError_::OrderError(error)
    }
}

impl From<SoldOut> for OrderError_ {
    fn from(error: SoldOut) -> Self {
        OrderError_::SoldOut(error)
    }
}

#[derive(Debug)]
pub enum OrderAgainError {
    OrderError(OrderError),
    SoldOut(SoldOut),
}

impl std::fmt::Display for OrderAgainError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderAgainError::OrderError(error) => error.fmt(out),
            OrderAgainError::SoldOut(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for OrderAgainError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OrderAgainError::OrderError(error) => error.source(),
            OrderAgainError::SoldOut(error) => error.source(),
        }
    }
}

impl From<OrderError> for OrderAgainError {
    fn from(error: OrderError) -> Self {
        OrderAgainError::OrderError(error)
    }
}

impl From<SoldOut> for OrderAgainError {
    fn from(error: SoldOut) -> Self {
        OrderAgainError::SoldOut(error)
    }
}

impl From<OrderError_> for OrderAgainError {
    fn from(error: OrderError_) -> Self {
        match error {
            OrderError_::OrderError(error) => OrderAgainError::OrderError(error),
            OrderError_::SoldOut(error) => OrderAgainError::SoldOut(error),
        }
    }
}

pub fn order(n: i64) -> Result<i64, OrderError_> {
    if n > 2 {
        return Err(OrderError_::OrderError(OrderError::new("too many".to_owned())));
    }
    if n > 1 {
        return Err(OrderError_::SoldOut(SoldOut::new("none left".to_owned())));
    }
    Ok(n)
}

pub fn order_again(n: i64) -> Result<i64, OrderAgainError> {
    Ok(order(n)?)
}

pub fn names(one: &NewRef) -> crn::Shared<Vec<String>> {
    let all: Vec<NewRef> = vec![one.clone(), one.clone()];
    let new: String = one.new_("!");
    let clone: String = one.clone_();
    let other_new: &NewRef = crn::item(&all, 0, 33);
    let other_new = other_new.borrow();
    let items: Vec<String> = vec![new, clone, other_new.name.clone()];
    drop(other_new);
    crn::shared(items)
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

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }
}
