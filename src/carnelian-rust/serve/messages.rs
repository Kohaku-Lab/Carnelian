//! Messages of the protocol: a head with the length, an empty line, and JSON.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use crate::imports::Json;

/// Reads the next message, or nothing when there are no more.
pub fn read(from: &mut impl BufRead) -> io::Result<Option<Json>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line)? == 0 {
            return Ok(None);
        }

        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }

    let Some(length) = length else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a message without its length"));
    };
    let mut body = vec![0; length];
    from.read_exact(&mut body)?;
    let text = String::from_utf8_lossy(&body);
    Ok(Some(Json::read(&text).unwrap_or(Json::Null)))
}

/// Writes a message.
pub fn write(to: &mut impl Write, message: &Json) -> io::Result<()> {
    let text = message.to_string();
    write!(to, "Content-Length: {}\r\n\r\n{text}", text.len())?;
    to.flush()
}

/// An object with these entries.
pub fn object<'a>(entries: impl IntoIterator<Item = (&'a str, Json)>) -> Json {
    let entries = entries.into_iter().map(|(name, value)| (name.to_owned(), value));
    Json::Object(entries.collect::<HashMap<String, Json>>())
}

/// A text.
pub fn text(text: impl Into<String>) -> Json {
    Json::Text(text.into())
}

/// The answer to the request with this `id`.
pub fn answer(id: &Json, result: Json) -> Json {
    object([("jsonrpc", text("2.0")), ("id", id.clone()), ("result", result)])
}

/// Says that the request with this `id` is nothing that this server does.
pub fn unknown(id: &Json, method: &str) -> Json {
    failure(id, -32601, format!("this server does not know `{method}`"))
}

/// Return a protocol error with a message for the editor.
pub fn failure(id: &Json, code: i32, message: String) -> Json {
    let why = object([("code", Json::Number(code.into())), ("message", text(message))]);
    object([("jsonrpc", text("2.0")), ("id", id.clone()), ("error", why)])
}

/// Something that the editor did not ask for.
pub fn notice(method: &str, params: Json) -> Json {
    object([("jsonrpc", text("2.0")), ("method", text(method)), ("params", params)])
}
