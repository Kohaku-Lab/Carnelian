// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Debug)]
pub struct OrderError {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl OrderError {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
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

#[derive(Debug)]
pub struct SoldOut {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl SoldOut {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct New {
    pub name: String,
}

impl New {
    pub fn new(name: String) -> Self {
        Self { name }
    }

    pub fn new_(&self, r#where: &str) -> String {
        format!("{}{}", self.name, r#where)
    }

    pub fn clone_(&self) -> String {
        self.name.clone()
    }
}

#[derive(Debug)]
pub enum OrderErrors {
    OrderError(OrderError),
    SoldOut(SoldOut),
}

impl std::fmt::Display for OrderErrors {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderErrors::OrderError(error) => error.fmt(out),
            OrderErrors::SoldOut(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for OrderErrors {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OrderErrors::OrderError(error) => error.source(),
            OrderErrors::SoldOut(error) => error.source(),
        }
    }
}

impl From<OrderError> for OrderErrors {
    fn from(error: OrderError) -> Self {
        OrderErrors::OrderError(error)
    }
}

impl From<SoldOut> for OrderErrors {
    fn from(error: SoldOut) -> Self {
        OrderErrors::SoldOut(error)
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

impl From<OrderErrors> for OrderAgainError {
    fn from(error: OrderErrors) -> Self {
        match error {
            OrderErrors::OrderError(error) => OrderAgainError::OrderError(error),
            OrderErrors::SoldOut(error) => OrderAgainError::SoldOut(error),
        }
    }
}

pub fn order(n: i64) -> Result<i64, OrderErrors> {
    if n > 2 {
        return Err(OrderError::new("too many".to_owned()).into());
    }
    if n > 1 {
        return Err(SoldOut::new("none left".to_owned()).into());
    }
    Ok(n)
}

pub fn order_again(n: i64) -> Result<i64, OrderAgainError> {
    Ok(order(n)?)
}

pub fn names(one: &New) -> Vec<String> {
    let all = vec![one.clone(), one.clone()];
    vec![one.new_("!"), one.clone_(), crn::item(&all, 0, 33).name.clone()]
}

mod crn {
    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
        }
    }
}
