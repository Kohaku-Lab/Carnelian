//! A list of what happened.

#[derive(Debug, Default)]
pub struct Log {
    lines: Vec<String>,
}

impl Log {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn add(&mut self, line: &str) {
        self.lines.push(line.to_owned());
    }

    pub fn len(&self) -> i64 {
        self.lines.len() as i64
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}
