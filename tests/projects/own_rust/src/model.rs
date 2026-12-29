//! What an order is.

/// The number of an order.
pub type OrderNo = u64;

/// Where an order is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Open,
    Paid,
    Sent,
}

/// How an order was paid.
#[derive(Clone, Debug, PartialEq)]
pub enum Payment {
    Cash,
    Card { last_digits: String },
    Split(i64, i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub item: String,
    pub count: i64,
    pub(crate) price: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub no: OrderNo,
    pub stage: Stage,
    pub lines: Vec<Line>,
    pub payment: Option<Payment>,
}

impl Order {
    /// How many things are in it.
    pub fn count(&self) -> i64 {
        self.lines.iter().map(|line| line.count).sum()
    }

    /// Changes where it is.
    pub fn go_to(&mut self, stage: Stage) {
        self.stage = stage;
    }
}

/// The price after what is taken off, which only this crate knows.
pub(crate) fn reduced(price: i64) -> i64 {
    price - price / 10
}

fn secret() -> i64 {
    7
}

/// Something with a part that nobody else sees.
#[derive(Clone, Debug, PartialEq)]
pub struct Sealed {
    pub name: String,
    code: i64,
}

impl Sealed {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_owned(), code: secret() }
    }

    pub fn opens(&self, code: i64) -> bool {
        self.code == code
    }
}
