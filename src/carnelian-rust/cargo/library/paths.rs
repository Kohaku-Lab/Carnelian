//! Paths into `carnelian-std` in the Rust of a program.

use std::collections::BTreeSet;

use crate::syntax::Texts;

/// The macros at the top of the crate that belong to its module `own`.
const OWN: [&str; 3] = ["family", "handles", "kind"];

/// The macros there that belong to no module.
const ALWAYS: [&str; 2] = ["error_family", "error_kind"];

/// The crate and its optional modules, for all files of one project.
#[derive(Default)]
pub struct Library {
    pub runtime: bool,
    pub needed: bool,
    pub features: BTreeSet<String>,
}

impl Library {
    /// Adds what a file needs. A type needs the crate alone, a module the feature of its name.
    pub fn add(&mut self, rust: &str) {
        if !rust.contains("carnelian_std") && !rust.contains("crn::block_on") {
            return;
        }

        let mut texts = Texts::new();
        let mut prefix = 0;
        let mut helper = false;

        for line in rust.lines() {
            texts.visit(line, |part| {
                if prefix == 3 && helper {
                    self.runtime |= part == "block_on";
                } else if prefix == 3 {
                    self.needed = true;
                    self.features.extend(feature(part).map(str::to_owned));
                } else if prefix == 6 && part == "python" {
                    self.features.insert(part.to_owned());
                }

                prefix = match part {
                    "carnelian_std" | "crn" => {
                        helper = part == "crn";
                        1
                    }
                    // Two modules have a part of their own for Python.
                    "shared" | "own" if prefix == 3 && !helper => 4,
                    ":" if matches!(prefix, 1 | 2 | 4 | 5) => prefix + 1,
                    _ => 0,
                };
            });
        }
    }

    /// A dependency on the given source with all the features of the program.
    pub fn line(&self, source: &str) -> String {
        let features = match self.features.is_empty() {
            true => String::new(),
            false => format!(", features = {:?}", self.features.iter().collect::<Vec<_>>()),
        };
        format!("carnelian-std = {{ {source}{features} }}")
    }
}

/// The optional module that a name at the top of the crate belongs to.
fn feature(part: &str) -> Option<&str> {
    if OWN.contains(&part) {
        return Some("own");
    }
    let is_module = part.starts_with(|c: char| c.is_ascii_lowercase())
        && part != "shared"
        && !ALWAYS.contains(&part);
    is_module.then_some(part)
}
