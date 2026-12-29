//! The standard library modules used by a file, under their own Rust namespace.

use std::collections::BTreeMap;

use crate::backend::rust::text::Rust;
use crate::lower::forms::Standard;
use crate::lower::name;
use crate::stdlib::ROOT;

/// A module and the modules below it.
#[derive(Default)]
struct Node<'a> {
    source: Option<&'a Standard>,
    children: BTreeMap<&'a str, Node<'a>>,
}

/// Writes the library once, including modules reached through other imports.
pub fn write(out: &mut Rust, library: &BTreeMap<String, Standard>) {
    if library.is_empty() {
        return;
    }

    let mut root = Node::default();
    for (path, source) in library {
        let mut here = &mut root;
        for part in path.split('/') {
            here = here.children.entry(part).or_default();
        }
        here.source = Some(source);
    }

    out.line(0, "\n#[allow(dead_code, unused_imports)]", None);
    out.line(0, &format!("pub(crate) mod {ROOT} {{"), None);
    children(out, &root, 1);
    out.line(0, "}", None);
}

/// Writes each module, with a path back to the root for its imports.
fn children(out: &mut Rust, node: &Node, depth: usize) {
    for (part, child) in &node.children {
        let part = name(part);
        out.line(0, &format!("pub mod {part} {{"), None);

        let above = "super::".repeat(depth + 1);
        match child.source {
            Some(Standard::Defined(one)) => {
                let (module, file) = one.as_ref();
                let rust = super::print(module, file);
                out.line(0, rust.text.trim_end_matches('\n'), None);
                out.line(0, &format!("use {above}{ROOT};"), None);
            }

            Some(Standard::Shared(path)) => {
                out.line(0, &format!("pub use {above}{path}::*;"), None);
            }
            None => {}
        }

        children(out, child, depth + 1);
        out.line(0, "}", None);
    }
}
