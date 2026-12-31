//! The requirements on a function passed to Rust.

use crate::imports::{Bounds, CallKind};

/// The kind of closure and its thread and lifetime requirements.
pub(super) fn read(word: &str) -> Option<Bounds> {
    let mut parts = word.split('+');
    let kind = match parts.next()? {
        "fn" => CallKind::Fn,
        "fnmut" => CallKind::FnMut,
        "fnonce" => CallKind::FnOnce,
        _ => return None,
    };

    Some(Bounds {
        kind,
        is_static: parts.clone().any(|part| part == "static"),
        send: parts.clone().any(|part| part == "send"),
        sync: parts.any(|part| part == "sync"),
    })
}
