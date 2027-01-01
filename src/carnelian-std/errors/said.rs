//! What is said of an error that ends nothing but is lost.

use std::fmt::{Debug, Display};

/// What an error says, or its name if that is nothing.
pub fn said(error: &(impl Display + Debug)) -> String {
    let said = error.to_string();
    if !said.is_empty() {
        return said;
    }

    // One of several stands in brackets behind its name there.
    let shown = format!("{error:?}");
    let name = shown.split([' ', '"', ')']).next().unwrap_or_default();
    name.trim_end_matches('(').rsplit('(').next().unwrap_or_default().to_owned()
}
