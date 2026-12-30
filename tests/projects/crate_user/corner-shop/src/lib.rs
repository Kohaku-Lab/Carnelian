//! A shop, with every kind of signature that a `.crn` file can call.

use std::fmt;

mod packs;
pub use packs::{covers, label, span, Boxed, Pack, Pair, Shipment, Sizes};

/// A quoted price or a reason to ask for one.
#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Ask,
    Price(i64),
    Range { low: i64, high: i64 },
}

/// What went wrong.
#[derive(Debug)]
pub enum Trouble {
    NotThere(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Trouble::NotThere(name) = self;
        write!(out, "there is no {name}")
    }
}

impl std::error::Error for Trouble {}

/// The text printed on a shelf label.
pub trait Label {
    fn label(&self) -> String;

    fn shelf(&self) -> String {
        format!("[{}]", self.label())
    }
}

/// Renders the label through a generic Rust call.
pub fn render<T: Label>(item: T) -> String {
    item.shelf()
}

/// A receipt printer that keeps its formatter after checkout.
pub struct Printer(Box<dyn Fn(i64) -> String + Send + Sync>);

impl Printer {
    pub fn new<F: Fn(i64) -> String + Send + Sync + 'static>(formatter: F) -> Self {
        Self(Box::new(formatter))
    }

    pub fn line(&self, count: i64) -> String {
        (self.0)(count)
    }
}

/// Runs a one-shot hook on a worker and waits for it to finish.
pub fn after_sale<F: FnOnce() + Send + 'static>(hook: F) {
    std::thread::spawn(hook).join().unwrap();
}

/// A collection with a known element type.
pub trait Storage {
    type Elem;
}

/// An extension of the collection trait using the same element type.
pub trait Data: Storage {}

/// A single product price.
pub struct Price(pub i64);

impl Storage for Price {
    type Elem = i64;
}

impl Data for Price {}

/// A crate method whose return type comes from its receiver's storage.
pub struct Slot<S>(pub S);

impl<S, A> Slot<S>
where
    S: Data<Elem = A>,
{
    pub fn replace(&self, value: A) -> A {
        value
    }
}

/// The first price, whose type is the item of the supplied iterator.
pub fn first<I: Iterator<Item = B>, B>(mut values: I) -> Option<B> {
    values.next()
}

/// Joins the words on a label.
pub fn join_words<I: Iterator<Item = String>>(words: I) -> String {
    words.collect::<Vec<_>>().join(" ")
}

/// The concrete borrow is a separate requirement on the iterator's item.
pub fn joined<I, B>(items: I) -> usize
where
    I: Iterator<Item = B>,
    B: std::borrow::Borrow<String>,
{
    items.map(|s| s.borrow().len()).sum()
}

/// Something to buy.
#[derive(Clone, Debug)]
pub struct Item {
    name: String,
    price: f64,
    count: u8,
}

impl Item {
    pub fn new(name: String, price: f64, count: u8) -> Self {
        Self { name, price, count }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn price(&self) -> f64 {
        self.price
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn is_cheaper(&self, other: &Item) -> bool {
        self.price < other.price
    }
}

/// All that is there. Nobody can copy it.
pub struct Shop {
    items: Vec<Item>,
    note: Option<String>,
}

impl Shop {
    pub fn open(items: Vec<Item>, note: Option<String>) -> Self {
        Self { items, note }
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn find(&self, name: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.name == name)
    }

    pub fn place(&self, name: &str) -> Option<usize> {
        self.items.iter().position(|item| item.name == name)
    }

    pub fn price(&self, name: &str) -> Result<f64, Trouble> {
        self.find(name).map(Item::price).ok_or_else(|| Trouble::NotThere(name.to_owned()))
    }

    /// Goes through the counts. It has something to do at its end, as many iterators have.
    pub fn counts(&self) -> Counts<'_> {
        Counts { items: &self.items }
    }
}

/// The counts of a shop.
pub struct Counts<'a> {
    items: &'a [Item],
}

impl Iterator for Counts<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        let (first, rest) = self.items.split_first()?;
        self.items = rest;
        Some(first.count)
    }
}

impl Drop for Counts<'_> {
    fn drop(&mut self) {
        self.items = &[];
    }
}

pub mod prices {
    /// Adds them up.
    pub fn total(prices: &[f64]) -> f64 {
        prices.iter().sum()
    }

    /// The names that are not empty.
    pub fn named(names: Vec<String>, other: Option<&str>) -> Vec<String> {
        names
            .into_iter()
            .map(|name| if name.is_empty() { other.unwrap_or("?").to_owned() } else { name })
            .collect()
    }
}

pub mod edges {
    //! Signatures at the edge of what a `.crn` file can call.

    use std::fmt;
    use std::rc::Rc;

    /// A place in a text.
    pub struct View<'a>(&'a str);

    impl<'a> View<'a> {
        pub fn text(&self) -> &str {
            self.0
        }
    }

    impl View<'static> {
        pub fn forever(&self) -> bool {
            true
        }
    }

    /// The lifetime of the result has no name.
    pub fn view(text: &str) -> View<'_> {
        View(text)
    }

    /// The text lasts longer than the result says.
    pub fn shorter<'a: 'b, 'b>(text: &'a str) -> View<'b> {
        View(text)
    }

    pub fn most() -> usize {
        usize::MAX
    }

    pub fn maybe_most() -> Option<usize> {
        Some(usize::MAX)
    }

    pub fn same(number: u8) -> u8 {
        number
    }

    pub fn for_good(text: &'static str) -> usize {
        text.len()
    }

    pub fn chosen<T>() -> i64 {
        1
    }

    /// A type with several forms.
    pub struct Form<T = i64>(pub T);

    impl Form<i64> {
        pub fn new() -> Self {
            Self(3)
        }
    }

    impl Form<bool> {
        pub fn is_yes(&self) -> bool {
            self.0
        }
    }

    /// An error that stays in its thread.
    #[derive(Debug)]
    pub struct Local(pub Rc<i64>);

    impl fmt::Display for Local {
        fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(out, "{} is wrong", self.0)
        }
    }

    impl std::error::Error for Local {}

    pub fn risky(number: i64) -> Result<i64, Local> {
        if number > 0 {
            Ok(number)
        } else {
            Err(Local(Rc::new(number)))
        }
    }
}
