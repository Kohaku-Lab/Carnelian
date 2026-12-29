//! The smallest piece of a line.

/// What a piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    Name,
    Number,
    Text,
    Open,
    Close,
    /// An operator, or a mark between things.
    Mark,
    /// A comment with a line for itself, between brackets.
    Comment,
}

/// A piece of a line, and how it stands there.
#[derive(Clone, Debug)]
pub struct Leaf {
    /// Another number for each piece of a line. It stays when lines are split.
    pub id: usize,
    pub kind: Kind,
    /// How it is written. A bracket that is not written has an empty one.
    pub text: String,
    /// Whether a space stands before it, unless it begins a line.
    pub has_space: bool,
    /// How well a line ends before it. 0 says that it does not.
    pub before: u8,
    /// How well a line ends behind it.
    pub behind: u8,
    /// The other bracket of a pair.
    pub partner: usize,
    /// Whether a bracket belongs to what stands before it, as in `f(x)` and `a[0]`.
    pub is_trailer: bool,
    /// The comments that stand behind it.
    pub notes: Vec<String>,
}

impl Leaf {
    /// A piece with nothing around it.
    pub fn new(id: usize, kind: Kind, text: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            text: text.into(),
            has_space: false,
            before: 0,
            behind: 0,
            partner: id,
            is_trailer: false,
            notes: Vec::new(),
        }
    }

    /// Whether it is written so.
    pub fn is(&self, text: &str) -> bool {
        self.text == text && !matches!(self.kind, Kind::Text | Kind::Comment)
    }

    /// Whether a value can begin with it, unless that is a sign or a word.
    pub fn begins_value(&self) -> bool {
        self.kind == Kind::Open || self.kind != Kind::Close && self.ends_value()
    }

    /// Whether a value can end with it.
    pub fn ends_value(&self) -> bool {
        match self.kind {
            Kind::Name | Kind::Number | Kind::Text | Kind::Close => true,
            Kind::Keyword => ["True", "False", "None"].contains(&self.text.as_str()),
            _ => false,
        }
    }
}
