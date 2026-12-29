use std::path::PathBuf;

use super::documents::path_of;
use super::messages::{answer, read, text, write};
use super::places::shown;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Json;
use crate::source::{SourceFile, Span};

#[test]
fn a_message_comes_back_as_it_was_written() {
    let said = "\"quotes\", a \\ and\n\u{1} 名字 😀";
    let message = answer(&Json::Number(7.0), Json::List(vec![text(said), Json::Bool(true)]));
    let mut out = Vec::new();
    write(&mut out, &message).unwrap();
    write(&mut out, &Json::Null).unwrap();

    let mut from = out.as_slice();
    assert_eq!(read(&mut from).unwrap(), Some(message));
    assert_eq!(read(&mut from).unwrap(), Some(Json::Null));
    assert_eq!(read(&mut from).unwrap(), None);
}

#[test]
fn a_number_is_written_as_the_protocol_wants_it() {
    let all = Json::List(vec![Json::Number(-32601.0), Json::Number(0.5), Json::Null]);
    assert_eq!(all.to_string(), "[-32601,0.5,null]");
    assert_eq!(text("a\"\\\n\u{1}").to_string(), r#""a\"\\\n\u0001""#);
}

#[test]
fn a_column_counts_as_editors_do() {
    let file = SourceFile::new("a.crn", "x = 1\r\ny = \"😀名\" + z\r\n");
    let at = file.text.find('z').unwrap();
    let wrong = Diagnostic::new(Kind::Name, Span::new(at, at + 1), "there is no `z`")
        .or("a new one", "z = ...");

    let made = shown(&file, &wrong);
    let start = made.get("range").get("start");
    assert_eq!((start.get("line").number(), start.get("character").number()), (1, 12));
    assert_eq!(made.get("range").get("end").get("character").number(), 13);
    assert_eq!(made.get("message").text(), "there is no `z`\na new one: z = ...");
}

#[test]
fn an_address_is_a_path() {
    let path = |address| path_of(address).unwrap();
    assert_eq!(path("file:///c%3A/my%20shop/%E5%BA%97.crn"), PathBuf::from("C:/my shop/店.crn"));
    assert_eq!(path("file:///home/ann/100%.crn"), PathBuf::from("/home/ann/100%.crn"));
    assert_eq!(path_of("untitled:Untitled-1"), None);
}
