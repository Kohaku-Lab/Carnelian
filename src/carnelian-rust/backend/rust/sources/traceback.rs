//! Mapping a Rust backtrace to Carnelian file, line and function names.

use std::backtrace::Backtrace;

/// A Carnelian frame from a mapped Rust line.
type Entry<'a> = (&'a str, usize, &'a str);
/// One mapped line: `(rust_line, file_idx, crn_line, name_idx, statement)`, where the last is the line of Rust
/// that its statement begins with.
type Row = (usize, usize, usize, usize, usize);
/// One generated Rust file suffix and its sorted mapped rows.
type Section<'a> = (&'a str, Vec<Row>);

/// Formats the Carnelian call stack for `info`, outermost first.
/// Empty when only one frame is present and it matches the stop location in `info`.
pub fn frames(info: &std::panic::PanicHookInfo<'_>, map: &str) -> String {
    let message = payload(info);
    let trace = Backtrace::force_capture().to_string();
    let found = collect(&trace, map);
    format_for(&found, &message)
}

/// Prints a stop message with its Carnelian traceback to stderr.
pub fn print_panic(info: &std::panic::PanicHookInfo<'_>, map: &str) {
    let trace = Backtrace::force_capture().to_string();
    let found = collect(&trace, map);
    let message = in_words(output_message(info), &found);
    let stack = format_for(&found, &message);
    if stack.is_empty() {
        eprintln!("{message}");
    } else {
        eprintln!("Traceback (most recent call last):\n{stack}\n{message}");
    }
}

/// Prints a Carnelian stop if the panic passed through `.crn` code; returns false for pure Rust.
pub fn print_if_mapped(info: &std::panic::PanicHookInfo<'_>, map: &str) -> bool {
    let message = output_message(info);
    let trace = Backtrace::force_capture().to_string();
    let found = collect(&trace, map);
    if found.is_empty() {
        return false;
    }

    let message = in_words(message, &found);
    let stack = format_for(&found, &message);
    if stack.is_empty() {
        eprintln!("{message}");
    } else {
        eprintln!("Traceback (most recent call last):\n{stack}\n{message}");
    }
    true
}

/// Says what happened, and where, if two names lead to one thing that changes while it is looked at.
fn in_words(message: String, found: &[Entry<'_>]) -> String {
    let Some((file, line, _)) = found.last() else { return message };
    let printing = || {
        found
            .iter()
            .any(|(_, _, name)| matches!(name.rsplit('.').next(), Some("__repr__" | "__str__")))
    };

    let what = if message.starts_with("RefCell already mutably borrowed") {
        "this is still changing, and cannot be looked at"
    } else if message.starts_with("RefCell already borrowed") {
        if printing() {
            "this cannot change while it is being printed"
        } else {
            "something still looks at this, and it cannot change"
        }
    } else {
        return message;
    };
    format!("{file}:{line}: {what}")
}

/// Formats `found`, returning empty when a single frame already matches `message`.
fn format_for(found: &[Entry<'_>], message: &str) -> String {
    if found.is_empty() {
        return String::new();
    }
    if found.len() == 1 {
        let (file, line, _) = found[0];
        if message.starts_with(&format!("{file}:{line}: ")) {
            return String::new();
        }
    }
    format_frames(found)
}

/// A command ends quietly when the reader of its stdout pipe has closed it.
fn output_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    let message = payload(info);
    let code = message
        .strip_prefix("failed printing to stdout: ")
        .and_then(|text| text.strip_suffix(')'))
        .and_then(|text| text.rsplit_once("(os error "))
        .and_then(|(_, code)| code.parse().ok());

    if code.is_some_and(|n| {
        std::io::Error::from_raw_os_error(n).kind() == std::io::ErrorKind::BrokenPipe
    }) {
        std::process::exit(0);
    }
    message
}

/// Extracts the text payload of a panic.
fn payload(info: &std::panic::PanicHookInfo<'_>) -> String {
    let text = info.payload().downcast_ref::<String>().cloned();
    let text = text.or_else(|| info.payload().downcast_ref::<&str>().map(|one| one.to_string()));
    text.unwrap_or_else(|| info.to_string())
}

/// Parses `map` on demand and resolves each backtrace frame to a Carnelian entry, outermost first.
pub fn collect<'a>(trace: &str, map: &'a str) -> Vec<Entry<'a>> {
    let (files, names, sections) = parse_map(map);

    let mut found: Vec<Entry<'_>> = Vec::new();
    let (mut symbol, mut inside, mut is_next) = ("", None, false);
    for line in trace.lines() {
        let Some((path, rust_line)) = at_line(line) else {
            symbol = line;
            continue;
        };
        let norm = path.replace('\\', "/");
        let Some((entry, statement)) = lookup(&norm, rust_line, &sections, &files, &names) else {
            is_next = false;
            continue;
        };

        // LLVM lets methods with the same lines share one, which the others only call. The outer one is
        // what the program called.
        let was_next = std::mem::replace(&mut is_next, true);
        let shared =
            |last: &&mut Entry<'_>| (last.0, last.1) == (entry.0, entry.1) && last.2 != entry.2;
        if let Some(last) = found.last_mut().filter(|last| was_next && shared(last)) {
            *last = entry;
            continue;
        }

        // The function around a closure is the same frame of the program, which is at the line in the closure.
        let is_around = inside.is_some_and(|(last, begins): (Entry<'_>, usize)| {
            last == entry || ((last.0, last.2) == (entry.0, entry.2) && begins == statement)
        });
        if !is_around {
            found.push(entry);
        }
        inside = is_closure(symbol).then_some((entry, statement));
    }

    found.reverse();
    found
}

/// Whether a line of a backtrace, such as `3: deep::{closure#0}`, names a closure: `{{closure}}`, `{closure#0}`, or
/// `closure$0` on Windows. The path before it may be missing, and types may follow in `<...>`.
fn is_closure(symbol: &str) -> bool {
    let path = symbol.split_once(": ").map_or(symbol, |(_, path)| path);
    let without_types = path.split('<').next().unwrap_or(path);

    // A function that takes a closure has the name of the closure among its types: `run::<main::{closure#0}>`.
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|one| one.is_ascii_digit());
    [path, without_types].iter().filter_map(|path| path.rsplit("::").next()).any(|name| {
        let number = name.strip_prefix("{closure#").and_then(|rest| rest.strip_suffix('}'));
        name == "{{closure}}" || number.or(name.strip_prefix("closure$")).is_some_and(is_number)
    })
}

/// Splits a traceback map into file names, function names, and per-Rust-file rows.
fn parse_map<'a>(map: &'a str) -> (Vec<&'a str>, Vec<&'a str>, Vec<Section<'a>>) {
    let (mut files, mut names, mut sections) = (Vec::new(), Vec::new(), Vec::new());

    for line in map.lines() {
        if let Some(rest) = line.strip_prefix("f ") {
            files.push(rest);
        } else if let Some(rest) = line.strip_prefix("n ") {
            names.push(rest);
        } else if let Some(suffix) = line.strip_prefix("@ ") {
            sections.push((suffix, Vec::new()));
        } else if let Some((_, rows)) = sections.last_mut() {
            rows.extend(parse_row(line));
        }
    }

    (files, names, sections)
}

/// Parses `<rust_line> <file_idx> <crn_line> <name_idx> <statement>`.
fn parse_row(line: &str) -> Option<Row> {
    let mut parts = line.split(' ').map(|one| one.parse().ok());
    Some((parts.next()??, parts.next()??, parts.next()??, parts.next()??, parts.next()??))
}

/// Extracts `(path, line)` from a Rust backtrace `at <path>:<line>[:<col>]` line.
fn at_line(line: &str) -> Option<(&str, usize)> {
    let rest = line.trim_start().strip_prefix("at ")?;
    let (path, tail) = rest.rsplit_once(':')?;
    let num: usize = tail.parse().ok()?;

    if let Some((before, maybe_line)) = path.rsplit_once(':') {
        if let Ok(actual) = maybe_line.parse::<usize>() {
            return Some((before, actual));
        }
    }
    Some((path, num))
}

/// Looks up `(path, rust_line)` in the parsed traceback map, and the line that its statement begins with.
fn lookup<'a>(
    path: &str,
    rust_line: usize,
    sections: &[Section<'a>],
    files: &[&'a str],
    names: &[&'a str],
) -> Option<(Entry<'a>, usize)> {
    let (_, rows) = sections.iter().find(|(suffix, _)| {
        path == *suffix
            || (path.ends_with(suffix) && path.as_bytes()[path.len() - suffix.len() - 1] == b'/')
    })?;
    let at = rows.binary_search_by_key(&rust_line, |row| row.0).ok()?;
    let (_, file_idx, crn_line, name_idx, statement) = rows[at];
    Some(((*files.get(file_idx)?, crn_line, *names.get(name_idx)?), statement))
}

/// Formats frames outermost-first, folding runs of more than three identical frames.
fn format_frames(frames: &[Entry<'_>]) -> String {
    let mut out = Vec::new();
    let mut at = 0;

    while at < frames.len() {
        let mut end = at + 1;
        while end < frames.len() && frames[end] == frames[at] {
            end += 1;
        }

        let count = end - at;
        let (file, line, name) = frames[at];
        for _ in 0..count.min(3) {
            out.push(format!("  {file}:{line}, in {name}"));
        }
        if count > 3 {
            let times = if count == 4 { "time" } else { "times" };
            out.push(format!("  [Previous line repeated {} more {times}]", count - 3));
        }
        at = end;
    }

    out.join("\n")
}
