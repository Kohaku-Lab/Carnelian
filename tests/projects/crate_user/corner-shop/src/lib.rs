//! A shop, with every kind of signature that a `.crn` file can call.

use std::fmt;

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
