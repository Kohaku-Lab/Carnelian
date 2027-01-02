//! Writing the helpers a file needs.

use crate::backend::rust::helpers::pointers;
use crate::backend::rust::helpers::references;
use crate::backend::rust::helpers::table::source;
use crate::backend::rust::helpers::used::used;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Helper, Module};

/// How a file calls a helper.
pub fn path(helper: Helper) -> String {
    format!("crn::{}", helper.name())
}

/// File and line passed to helpers when a module holds code copied from another file.
const AT_PLACE: &str = "\
/// File and line of a runtime stop.
#[derive(Copy, Clone)]
pub struct At(pub &'static str, pub u32);
impl std::fmt::Display for At {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, \"{}:{}\", self.0, self.1)
    }
}
";

/// Writes the helpers that a file calls, and those that others have `asked` for. `name` is the
/// `.crn` file that a stop names. Without one it names the line of the Rust that called the helper.
pub fn write(
    out: &mut Rust,
    module: &Module,
    name: Option<&str>,
    has_copied: bool,
    families: std::collections::BTreeSet<&'static str>,
) {
    let source = |helper: Helper| pointers::source(helper).unwrap_or_else(|| source(helper));
    let needed = &used(&module.helpers, &module.asked, &out.text, source);

    // The name stands inside a text that has braces of its own.
    let name =
        name.map(|name| name.escape_debug().to_string().replace('{', "{{").replace('}', "}}"));
    let placed = |source: String| match &name {
        Some(_) if has_copied => with_at(&source),
        Some(name) => source.replace("{FILE}", name),
        None => without_line(&source),
    };

    let sources = needed.iter().map(|&helper| {
        let text = source(helper);
        placed(parse_layout(helper, text, module))
    });
    let mut sources: Vec<String> = sources.collect();
    if has_copied && name.is_some() && sources.iter().any(|source| source.contains("line: At")) {
        sources.insert(0, AT_PLACE.to_owned());
    }

    let handles = references::definitions(module);
    let mut all = pointers::definitions(out.pointers, &out.text, needed, &handles);
    if module.needs.contexts {
        all.push(contexts(module));
    }

    add_named(&out.text, &handles, &mut all);
    all.extend(families.into_iter().map(|error| format!("pub use carnelian_std::{error};\n")));

    all.extend(handles);
    all.append(&mut sources);

    if all.is_empty() {
        return;
    }

    // What only a test calls is not there otherwise. Any file may show an object of a class below its own.
    let has_tests = module.functions.iter().any(|one| one.is_test);
    let has_families = module.structs.iter().any(|one| !one.families.is_empty());
    let mark = if has_tests || has_families { "#[allow(dead_code)]\n" } else { "" };
    out.line(0, &format!("\n{mark}mod crn {{"), None);
    out.line(1, all.join("\n").trim_end(), None);
    out.line(0, "}", None);

    if module.needs.contexts {
        export_contexts(out, module);
    }
}

/// Extra definitions named directly in the generated declarations.
fn add_named(text: &str, handles: &[String], all: &mut Vec<String>) {
    if super::used::says(text, "crn::", "once_for_all") {
        all.push(without_head(include_str!("sources/once_for_all.rs")));
    }
    if text.contains("crn::kin::") && !handles.iter().any(|one| one.contains("handles!")) {
        all.push("pub use carnelian_std::own::kin;\n".to_owned());
    }
}

/// One shared Rust type per kind of history used by the project.
fn export_contexts(out: &mut Rust, module: &Module) {
    let local = if module.needs.local_history { "LocalPrior, " } else { "" };
    let recorded = if module.needs.recorded { "Recorded, " } else { "" };
    let exports = format!("Prior, {local}{recorded}Contexts, io_previous, io_failed, Pending, Cleanup, during, closed");
    out.line(0, &format!("#[doc(hidden)]\n#[allow(unused_imports)]\npub mod __crn_contexts {{ pub use super::crn::{{{exports}}}; }}"), None);
    out.line(0, "#[allow(unused_imports)]\npub use crn::Contexts;", None);
}

/// The definition and constructors of the parse error used throughout this project.
fn parse_layout(helper: Helper, text: &str, module: &Module) -> String {
    if helper == Helper::Stop && module.needs.silent_errors {
        return without_head(include_str!("sources/stops/stop_named.rs"));
    }

    if helper == Helper::ParseError && module.needs.local_parse {
        return without_head(text)
            .replace("std::sync::Arc<dyn std::error::Error + Send + Sync>", "LocalPrior")
            .replace("value.as_ref() as _", "value.error()");
    }

    if module.needs.parse_history {
        return without_head(text);
    }
    if helper == Helper::ParseError {
        return without_head(include_str!("sources/texts/reading/message.rs"));
    }

    let text = without_head(text);
    if !text.contains("ParseError {") {
        return text;
    }
    text.replace("ParseError { __prior: Vec::new(), ", "ParseError { ")
}

/// What errors keep of those before them: its Rust, or the module of the project that has it.
fn contexts(module: &Module) -> String {
    let above = || (module.depth > 0).then(|| vec!["super"; module.depth].join("::"));

    match module.context_owner.clone().or_else(above) {
        Some(path) => {
            format!("#[allow(unused_imports)]\npub use super::{path}::__crn_contexts::*;\n")
        }
        None => {
            let mut source = without_head(include_str!("sources/contexts.rs"));

            if module.needs.local_history {
                source.push_str(&without_head(include_str!("sources/local_prior.rs")));
            }
            if module.needs.recorded {
                source.push_str(&without_head(include_str!("sources/recorded.rs")));
            }
            source
        }
    }
}

/// Rewrites a helper so each call passes its own file name and line number.
fn with_at(source: &str) -> String {
    source.replace("line: u32", "line: At").replace("{FILE}:{line}: ", "{line}: ")
}

/// The Rust of a helper without the line that says what the file is for.
fn without_head(source: &str) -> String {
    source.lines().skip(2).map(|line| format!("{line}\n")).collect()
}

/// The Rust of a helper that gets no number of a line. Rust itself tells where it was called.
fn without_line(source: &str) -> String {
    if !source.contains("line: u32") {
        return source.to_owned();
    }

    // The mark stands above each function that got the number.
    let mut out = String::new();
    let functions = source.split_inclusive("pub fn ").collect::<Vec<_>>();
    for (at, part) in functions.iter().enumerate() {
        let next = functions.get(at + 1).and_then(|next| next.split('{').next());
        let is_marked = next.is_some_and(|head| head.contains("line: u32"));

        match part.strip_suffix("pub fn ").filter(|_| is_marked) {
            Some(before) => {
                let space = &before[before.rfind('\n').map_or(0, |end| end + 1)..];
                out += &format!("{before}#[track_caller]\n{space}pub fn ");
            }
            None => out += part,
        }
    }

    let gone = ["    line: u32,\n", ", line: u32", "line: u32", "{FILE}:{line}: "];
    let out = gone.iter().fold(out, |out, gone| out.replace(gone, ""));
    out.replace(", line)", ")")
}
