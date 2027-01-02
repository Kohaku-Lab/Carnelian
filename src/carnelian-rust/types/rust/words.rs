//! The names that a text of Rust says. `r#box` is one of them, and says neither `r` nor `box`.

/// Whether a letter can be a part of a name.
pub fn is_part(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '_' | '#')
}

/// Every word of a text, in their order.
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter| !is_part(letter)).filter(|word| !word.is_empty())
}

/// Where a text says a name, and not only a part of another one.
pub fn places<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let is_whole = move |at: &usize| {
        !text[..*at].ends_with(is_part) && !text[at + name.len()..].starts_with(is_part)
    };
    text.match_indices(name).map(|(at, _)| at).filter(is_whole)
}

/// A name without the mark that lets it be a word of Rust.
pub fn bare(text: &str) -> &str {
    text.strip_prefix("r#").unwrap_or(text)
}
