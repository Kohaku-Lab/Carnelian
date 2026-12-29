//! Words of a text, each a piece of it.

/// The pieces of a text between its space.
pub fn words(text: &str) -> Vec<&str> {
    let is_space = |one: char| match one {
        '\t'..='\r' | '\x1c'..=' ' => true,
        _ => one > '\x7f' && one.is_whitespace(),
    };

    // Most lines have no more words than there is room for here.
    let (mut found, mut from) = (Vec::with_capacity(8), 0);
    for (at, one) in text.char_indices().filter(|(_, one)| is_space(*one)) {
        if from < at {
            found.push(&text[from..at]);
        }
        from = at + one.len_utf8();
    }
    if from < text.len() {
        found.push(&text[from..]);
    }
    found
}
