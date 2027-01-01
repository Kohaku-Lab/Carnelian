//! What the methods of texts, bytes and numbers do. None of them changes anything.

use crate::contracts::builtins::absent::{not_of_bytes, not_of_numbers, not_of_texts};
use crate::contracts::builtins::absent::{one_text, parts_of_a_text};
use crate::contracts::contract::{Contract, Gives};
use crate::types::builtins::Method;

/// A stretch of the text at hand.
fn piece(rust: &'static str) -> Contract {
    Contract::of(rust).gives(Gives::Piece(0))
}

/// Something new made of the text at hand, such as a list of its parts.
fn new(rust: &'static str) -> Contract {
    Contract::of(rust).gives(Gives::New)
}

/// A method of a text, with so many arguments besides the text.
pub fn of_text(method: Method, count: usize) -> Option<Contract> {
    Some(match method {
        Method::Lower => Contract::of("{0}.to_lowercase()"),
        Method::Upper => Contract::of("{0}.to_uppercase()"),
        Method::Title => Contract::of("crn::title({0})"),
        Method::Capitalize => Contract::of("crn::capitalize({0})"),
        Method::Casefold => Contract::of("crn::casefold({0})"),
        Method::Swapcase => Contract::of("crn::swapcase({0})"),
        Method::Replace if count == 3 => Contract::of("crn::replace_n({0}, {1}, {2}, {3})"),
        Method::Replace => Contract::of("{0}.replace({1}, {2})"),

        Method::Ljust => Contract::of("crn::ljust({0}, {1}, {2|\" \"}, {line})"),
        Method::Rjust => Contract::of("crn::rjust({0}, {1}, {2|\" \"}, {line})"),
        Method::Center => Contract::of("crn::center({0}, {1}, {2|\" \"}, {line})"),
        Method::Zfill => Contract::of("crn::zfill({0}, {1})"),
        Method::ExpandTabs => Contract::of("crn::expandtabs({0}, {1|8})"),

        Method::StartsWith => Contract::of("{0}.starts_with({1})"),
        Method::EndsWith => Contract::of("{0}.ends_with({1})"),
        Method::Find => Contract::of("crn::text_find({0}, {1}, {2|0}, {3|i64::MAX})"),
        Method::Rfind => Contract::of("crn::text_rfind({0}, {1}, {2|0}, {3|i64::MAX})"),
        Method::Index => Contract::of("crn::text_index({0}, {1}, {2|0}, {3|i64::MAX}, {line})"),
        Method::Rindex => Contract::of("crn::text_rindex({0}, {1}, {2|0}, {3|i64::MAX}, {line})"),
        Method::Count => Contract::of("crn::text_count({0}, {1}, {2|0}, {3|i64::MAX})"),

        parts_of_a_text!() => return parts_of_text(method, count),
        not_of_texts!() => return None,
    })
}

/// A method that cuts a text, puts texts together, or asks what a text is made of.
fn parts_of_text(method: Method, count: usize) -> Option<Contract> {
    Some(match method {
        Method::Strip if count == 0 => piece("crn::strip({0})"),
        Method::Lstrip if count == 0 => {
            piece("{0}.trim_start_matches(|one: char| one.is_whitespace() || ('\\x1c'..='\\x1f').contains(&one))")
        }
        Method::Rstrip if count == 0 => {
            piece("{0}.trim_end_matches(|one: char| one.is_whitespace() || ('\\x1c'..='\\x1f').contains(&one))")
        }

        Method::Strip => piece("{0}.trim_matches({1:characters})"),
        Method::Lstrip => piece("{0}.trim_start_matches({1:characters})"),
        Method::Rstrip => piece("{0}.trim_end_matches({1:characters})"),
        Method::RemovePrefix => piece("crn::remove_prefix({0}, {1})"),
        Method::RemoveSuffix => piece("crn::remove_suffix({0}, {1})"),

        Method::Partition => Contract::of("crn::partition({0}, {1}, false, {line})"),
        Method::Rpartition => Contract::of("crn::partition({0}, {1}, true, {line})"),
        Method::Split if count == 0 => new("crn::split_space({0})"),
        Method::Rsplit if count == 0 => new("crn::split_space({0})"),
        Method::Split => new("crn::split_n({0}, {?1}, {2|-1}, false, {line})"),
        Method::Rsplit => new("crn::split_n({0}, {?1}, {2|-1}, true, {line})"),
        Method::SplitLines => new("crn::splitlines({0}, {1|false})"),
        Method::Chars => new("{0}.chars().map(String::from).collect::<Vec<_>>()"),
        Method::Join => Contract::of("{1}.join({0})"),

        Method::IsAlnum => {
            Contract::of("(!{0}.is_empty() && {0}.chars().all(char::is_alphanumeric))")
        }
        Method::IsAscii => Contract::of("{0}.is_ascii()"),
        Method::IsUpper => Contract::of("crn::is_case({0}, true)"),
        Method::IsLower => Contract::of("crn::is_case({0}, false)"),

        Method::IsDigit => Contract::of("crn::is_digit({0})"),
        Method::IsAlpha => Contract::of("crn::is_alpha({0})"),
        Method::IsSpace => Contract::of("crn::is_space({0})"),
        Method::Encode => Contract::of("{0}.as_bytes().to_vec()"),
        one_text!() | not_of_texts!() => return None,
    })
}

/// A method of bytes.
pub fn of_bytes(method: Method) -> Option<Contract> {
    Some(match method {
        Method::Decode => Contract::of("crn::decode({0})").fails(),
        Method::Hex => Contract::of("crn::hex({0})"),
        Method::Upper => Contract::of("{0}.to_ascii_uppercase()"),
        Method::Lower => Contract::of("{0}.to_ascii_lowercase()"),
        Method::Replace => Contract::of("crn::bytes_replace({0}, {1}, {2}, {3|-1})"),
        Method::Join => Contract::of("{1}.join({0})"),

        Method::StartsWith => Contract::of("{0}.starts_with({1})"),
        Method::EndsWith => Contract::of("{0}.ends_with({1})"),
        Method::Find => Contract::of("crn::bytes_find({0}, {1}, {2|0}, {3|i64::MAX}, false)"),
        Method::Rfind => Contract::of("crn::bytes_find({0}, {1}, {2|0}, {3|i64::MAX}, true)"),
        Method::Index => {
            Contract::of("crn::bytes_index({0}, {1}, {2|0}, {3|i64::MAX}, false, {line})")
        }
        Method::Rindex => {
            Contract::of("crn::bytes_index({0}, {1}, {2|0}, {3|i64::MAX}, true, {line})")
        }
        Method::Count => Contract::of("crn::bytes_count({0}, {1}, {2|0}, {3|i64::MAX})"),

        Method::Strip => piece("crn::bytes_strip({0}, {?1}, true, true)"),
        Method::Lstrip => piece("crn::bytes_strip({0}, {?1}, true, false)"),
        Method::Rstrip => piece("crn::bytes_strip({0}, {?1}, false, true)"),
        Method::RemovePrefix => piece("{0}.strip_prefix({1}).unwrap_or({0})"),
        Method::RemoveSuffix => piece("{0}.strip_suffix({1}).unwrap_or({0})"),

        Method::Split => new("crn::bytes_split({0}, {?1}, {2|-1}, {line})"),
        Method::SplitLines => new("crn::bytes_splitlines({0}, {1|false})"),
        Method::Partition => Contract::of("crn::bytes_partition({0}, {1}, {line})"),

        Method::IsDigit => Contract::of("(!{0}.is_empty() && {0}.iter().all(u8::is_ascii_digit))"),
        Method::IsSpace => Contract::of(
            "(!{0}.is_empty() && {0}.iter().all(|one| matches!(one, b' ' | b'\\t'..=b'\\r')))",
        ),
        not_of_bytes!() => return None,
    })
}

/// A method of a number, or of a tuple whose parts are all of one type.
pub fn of_number(method: Method) -> Option<Contract> {
    Some(match method {
        Method::BitCount => Contract::of("i64::from({0}.unsigned_abs().count_ones())"),
        Method::BitLength => Contract::of("i64::from(64 - {0}.unsigned_abs().leading_zeros())"),
        Method::IsInteger => Contract::of("({0}.fract() == 0.0)"),

        Method::Count => Contract::of("crn::list_count(&{0:parts}, {&1})"),
        Method::Index => {
            Contract::of("crn::list_index(&{0:parts}, {&1}, {2|0}, {3|i64::MAX}, {line})")
        }
        not_of_numbers!() => return None,
    })
}
