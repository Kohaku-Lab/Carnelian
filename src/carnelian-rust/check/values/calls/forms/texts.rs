//! Forms of text (`str`) methods.

use crate::types::builtins::Method;
use crate::types::Type;

/// The form of a method of a text.
pub(super) fn of_text(method: Method, count: usize) -> (Vec<Type>, Type, &'static str) {
    let texts = Type::List(Box::new(Type::Str));
    let parts = Type::Tuple(vec![Type::Str, Type::Str, Type::Str]);

    match method {
        Method::Chars => (vec![], texts, "text.chars()"),
        Method::Split => of_text_split("text.split", count),
        Method::Rsplit => of_text_split("text.rsplit", count),
        Method::SplitLines if count == 0 => (vec![], texts, "text.splitlines()"),
        Method::SplitLines => (vec![Type::Bool], texts, "text.splitlines(keepends)"),
        Method::Join => (vec![texts], Type::Str, "between.join(texts)"),
        Method::Replace => (vec![Type::Str, Type::Str], Type::Str, "text.replace(old, new)"),

        Method::Find => of_text_search("text.find", count),
        Method::Rfind => of_text_search("text.rfind", count),
        Method::Index => of_text_search("text.index", count),
        Method::Rindex => of_text_search("text.rindex", count),
        Method::Count => of_text_search("text.count", count),
        Method::Ljust => of_text_pad("text.ljust", count),
        Method::Rjust => of_text_pad("text.rjust", count),
        Method::Center => of_text_pad("text.center", count),

        Method::Partition => (vec![Type::Str], parts, "text.partition(sep)"),
        Method::Rpartition => (vec![Type::Str], parts, "text.rpartition(sep)"),
        Method::StartsWith => (vec![Type::Str], Type::Bool, "text.startswith(start)"),
        Method::EndsWith => (vec![Type::Str], Type::Bool, "text.endswith(end)"),
        Method::RemovePrefix => (vec![Type::Str], Type::Str, "text.removeprefix(prefix)"),
        Method::RemoveSuffix => (vec![Type::Str], Type::Str, "text.removesuffix(suffix)"),
        Method::Zfill => (vec![Type::Int], Type::Str, "text.zfill(width)"),
        Method::ExpandTabs if count == 0 => (vec![], Type::Str, "text.expandtabs()"),
        Method::ExpandTabs => (vec![Type::Int], Type::Str, "text.expandtabs(tabsize)"),

        _ => of_text_case_or_check(method, count),
    }
}

/// The form of text predicates, case conversions, and trimming methods.
fn of_text_case_or_check(method: Method, count: usize) -> (Vec<Type>, Type, &'static str) {
    match method {
        Method::IsAlnum => (vec![], Type::Bool, "text.isalnum()"),
        Method::IsAlpha => (vec![], Type::Bool, "text.isalpha()"),
        Method::IsAscii => (vec![], Type::Bool, "text.isascii()"),
        Method::IsDigit => (vec![], Type::Bool, "text.isdigit()"),
        Method::IsLower => (vec![], Type::Bool, "text.islower()"),
        Method::IsSpace => (vec![], Type::Bool, "text.isspace()"),
        Method::IsUpper => (vec![], Type::Bool, "text.isupper()"),

        Method::Encode => (vec![], Type::Bytes, "text.encode()"),
        Method::Lower => (vec![], Type::Str, "text.lower()"),
        Method::Upper => (vec![], Type::Str, "text.upper()"),
        Method::Title => (vec![], Type::Str, "text.title()"),
        Method::Capitalize => (vec![], Type::Str, "text.capitalize()"),
        Method::Casefold => (vec![], Type::Str, "text.casefold()"),
        Method::Swapcase => (vec![], Type::Str, "text.swapcase()"),

        Method::Lstrip if count == 0 => (vec![], Type::Str, "text.lstrip()"),
        Method::Lstrip => (vec![Type::Str], Type::Str, "text.lstrip(chars)"),
        Method::Rstrip if count == 0 => (vec![], Type::Str, "text.rstrip()"),
        Method::Rstrip => (vec![Type::Str], Type::Str, "text.rstrip(chars)"),
        Method::Strip if count == 0 => (vec![], Type::Str, "text.strip()"),
        _ => (vec![Type::Str], Type::Str, "text.strip(chars)"),
    }
}

/// The form of `split` or `rsplit` on a text with 0, 1, or 2 arguments.
fn of_text_split(name: &'static str, count: usize) -> (Vec<Type>, Type, &'static str) {
    let texts = Type::List(Box::new(Type::Str));
    let sep = Type::Str.or_none();
    match (name, count) {
        ("text.split", 0) => (vec![], texts, "text.split()"),
        ("text.split", 1) => (vec![sep], texts, "text.split(between)"),
        ("text.split", _) => (vec![sep, Type::Int], texts, "text.split(between, maxsplit)"),

        (_, 0) => (vec![], texts, "text.rsplit()"),
        (_, 1) => (vec![sep], texts, "text.rsplit(between)"),
        _ => (vec![sep, Type::Int], texts, "text.rsplit(between, maxsplit)"),
    }
}

/// The form of `find`, `rfind`, `index`, `rindex`, or `count` on a text with 1, 2, or 3 arguments.
fn of_text_search(name: &'static str, count: usize) -> (Vec<Type>, Type, &'static str) {
    let takes = match count {
        1 => vec![Type::Str],
        2 => vec![Type::Str, Type::Int],
        _ => vec![Type::Str, Type::Int, Type::Int],
    };

    let written = match (name, count) {
        ("text.find", 1) => "text.find(sub)",
        ("text.find", 2) => "text.find(sub, start)",
        ("text.find", _) => "text.find(sub, start, end)",
        ("text.rfind", 1) => "text.rfind(sub)",
        ("text.rfind", 2) => "text.rfind(sub, start)",
        ("text.rfind", _) => "text.rfind(sub, start, end)",

        ("text.index", 1) => "text.index(sub)",
        ("text.index", 2) => "text.index(sub, start)",
        ("text.index", _) => "text.index(sub, start, end)",
        ("text.rindex", 1) => "text.rindex(sub)",
        ("text.rindex", 2) => "text.rindex(sub, start)",
        ("text.rindex", _) => "text.rindex(sub, start, end)",

        (_, 1) => "text.count(sub)",
        (_, 2) => "text.count(sub, start)",
        _ => "text.count(sub, start, end)",
    };
    (takes, Type::Int, written)
}

/// The form of `ljust`, `rjust`, or `center` on a text with 1 or 2 arguments.
fn of_text_pad(name: &'static str, count: usize) -> (Vec<Type>, Type, &'static str) {
    match (name, count) {
        ("text.ljust", 1) => (vec![Type::Int], Type::Str, "text.ljust(width)"),
        ("text.ljust", _) => (vec![Type::Int, Type::Str], Type::Str, "text.ljust(width, fill)"),
        ("text.rjust", 1) => (vec![Type::Int], Type::Str, "text.rjust(width)"),
        ("text.rjust", _) => (vec![Type::Int, Type::Str], Type::Str, "text.rjust(width, fill)"),
        (_, 1) => (vec![Type::Int], Type::Str, "text.center(width)"),
        _ => (vec![Type::Int, Type::Str], Type::Str, "text.center(width, fill)"),
    }
}
