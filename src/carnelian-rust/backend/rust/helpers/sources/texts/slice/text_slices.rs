//! Repeated slices of one text.

/// ASCII has one byte per character. Other texts need one offset per character, only on first use.
pub struct TextSlices<'a> {
    text: &'a str,
    offsets: Option<std::sync::OnceLock<Box<[usize]>>>,
}

impl<'a> TextSlices<'a> {
    /// A text that stays the same throughout the walk.
    pub fn new(text: &'a str) -> Self {
        let offsets = (!text.is_ascii()).then(std::sync::OnceLock::new);
        Self { text, offsets }
    }

    /// The part from `from` up to `to`, counting negative bounds from the end.
    pub fn slice(&self, from: i64, to: i64) -> &'a str {
        let offsets = self.offsets.as_ref().map(|table| {
            table.get_or_init(|| self.text.char_indices().map(|(byte, _)| byte).collect())
        });
        let count = offsets.map_or(self.text.len(), |all| all.len()) as i64;
        let byte = |at: i64| {
            let i = (if at < 0 { at + count } else { at }).clamp(0, count) as usize;
            offsets.map_or(i, |all| all.get(i).copied().unwrap_or(self.text.len()))
        };
        let start = byte(from);
        &self.text[start..byte(to).max(start)]
    }
}
