//! MessagePack for rows and doors: the writer and the reader hold what belongs to others, and `bytes.crn` knows
//! what the bytes mean.

use super::bytes::{self, Found, Head};

/// Writes values, one behind the other.
pub struct Packer<'a>(pub &'a mut Vec<u8>);

impl Packer<'_> {
    pub fn nil(&mut self) {
        self.0.push(0xc0);
    }

    pub fn bool(&mut self, value: bool) {
        self.0.push(0xc2 + value as u8);
    }

    pub fn uint(&mut self, value: u64) {
        bytes::put_uint(self.0, value);
    }

    pub fn int(&mut self, value: i64) {
        bytes::put_int(self.0, value);
    }

    pub fn float(&mut self, value: f64) {
        bytes::put_float(self.0, value);
    }

    pub fn str(&mut self, value: &str) {
        bytes::put_text_head(self.0, value.len());
        self.0.extend(value.as_bytes());
    }

    pub fn bin(&mut self, value: &[u8]) {
        bytes::put_bin_head(self.0, value.len());
        self.0.extend(value);
    }

    /// `count` values follow.
    pub fn list(&mut self, count: usize) {
        bytes::put_list_head(self.0, count);
    }

    /// `count` pairs of values follow.
    pub fn map(&mut self, count: usize) {
        bytes::put_map_head(self.0, count);
    }
}

/// The next value, or the beginning of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    Nil,
    Bool(bool),
    Uint(u64),
    Int(i64),
    Float(f64),
    Str(&'a str),
    Bin(&'a [u8]),
    /// So many values follow.
    List(usize),
    /// So many pairs of values follow.
    Map(usize),
}

/// Reads values, one behind the other. None: what is there is something else.
#[derive(Clone, Copy)]
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn head(&mut self) -> Option<Head> {
        let Found { head, size } = bytes::head_of(self.0)?;
        self.take(size)?;
        Some(head)
    }

    /// The next value; of a list or a map its beginning.
    pub fn any(&mut self) -> Option<Value<'a>> {
        Some(match self.head()? {
            Head::Nil => Value::Nil,
            Head::Bool { value } => Value::Bool(value),
            Head::Uint { value } => Value::Uint(value),
            Head::Int { value } => Value::Int(value),
            Head::Float { value } => Value::Float(value),
            Head::Text { size } => Value::Str(std::str::from_utf8(self.take(size)?).ok()?),
            Head::Bin { size } => Value::Bin(self.take(size)?),
            Head::List { count } => Value::List(count),
            Head::Map { count } => Value::Map(count),
        })
    }

    /// A counting number, in whatever form its writer has given it.
    pub fn uint(&mut self) -> Option<u64> {
        bytes::counting(self.head()?)
    }

    pub fn bool(&mut self) -> Option<bool> {
        if let Value::Bool(value) = self.any()? {
            Some(value)
        } else {
            None
        }
    }

    pub fn str(&mut self) -> Option<&'a str> {
        if let Value::Str(value) = self.any()? {
            Some(value)
        } else {
            None
        }
    }

    pub fn list(&mut self) -> Option<usize> {
        if let Value::List(count) = self.any()? {
            Some(count)
        } else {
            None
        }
    }

    pub fn map(&mut self) -> Option<usize> {
        if let Value::Map(count) = self.any()? {
            Some(count)
        } else {
            None
        }
    }

    /// The bytes of the next value, whatever it is.
    pub fn value(&mut self) -> Option<&'a [u8]> {
        self.take(bytes::size_of_value(self.0)?)
    }
}
