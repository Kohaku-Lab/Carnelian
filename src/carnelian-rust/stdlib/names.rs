//! Repairs for obsolete library names, scoped to their original declarations.

use super::ROOT;

/// A concrete implementation reachable through a public library call.
pub fn internal_entry(path: &str, name: &str) -> bool {
    match path {
        "std/seq.crn" => name == "_reduce",
        "std/collections.crn" => {
            matches!(name, "_update_counter" | "_update_counts" | "_from_counts" | "_from_counter")
        }
        "std/itertools.crn" => {
            let entries =
                ["_walk", "_forever", "_lists", "_accumulate", "_starting", "_groupby", "_filled"];
            entries.contains(&name)
        }
        _ => false,
    }
}

/// An import or the expression to use in place of a removed function.
pub fn replacement(path: &str, name: &str) -> Option<&'static str> {
    let module = path.strip_prefix(ROOT)?.strip_prefix("::")?;
    Some(match (module, name) {
        ("seq", "take_while" | "takewhile") => "from std.itertools import takewhile",
        ("seq", "drop_while" | "dropwhile") => "from std.itertools import dropwhile",
        ("seq", "fold") => "reduce(step, items, initial)",
        ("math", "infinity") => "inf",
        ("fs", "mkdir") => "create_dir",
        ("fs", "mkdir_all") => "create_dir_all",
        ("path", "extension") => "suffix",
        ("path", "with_extension") => "with_suffix(path, \".txt\")",
        ("regex", "find_all") => "find_iter(pattern, text)",

        ("text", "trim_prefix") => "text.removeprefix(prefix)",
        ("text", "trim_suffix") => "text.removesuffix(suffix)",
        ("text", "trim_start") => "text.lstrip()",
        ("text", "trim_end") => "text.rstrip()",
        ("text", "is_whitespace") => "text.isspace()",
        ("text", "count") => "text.count(needle)",
        ("text", "pad_left") => "text.rjust(width, fill)",
        ("text", "pad_right") => "text.ljust(width, fill)",
        ("text", "center") => "text.center(width, fill)",
        _ => return None,
    })
}

/// A method or subscript on the original receiver.
pub fn member(owner: &str, name: &str) -> Option<&'static str> {
    let class = owner.strip_prefix(ROOT)?.strip_prefix("::")?;
    Some(match (class, name) {
        ("collections::Deque", "push_back") => ".append(item)",
        ("collections::Deque", "push_front") => ".appendleft(item)",
        ("collections::Deque", "pop_back") => ".pop()",
        ("collections::Deque", "pop_front") => ".popleft()",
        ("collections::Deque", "front") => "[0]",
        ("collections::Deque", "back") => "[-1]",
        ("collections::Deque", "get") => "[i]",

        ("collections::Counter", "add") => "[item] += amount",
        ("collections::Counter", "add_many" | "merge") => ".update(items)",
        ("regex::Regex", "find_all") => ".find_iter(text)",
        _ => return None,
    })
}
