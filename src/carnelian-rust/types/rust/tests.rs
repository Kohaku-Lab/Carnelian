//! Tests for the names in a text of Rust.

use super::{bare, places, words};

#[test]
fn a_raw_name_is_one_word() {
    let text = "let r = r#box.r + box_ + &mut r#type;";
    let all: Vec<&str> = words(text).collect();
    assert_eq!(all, ["let", "r", "r#box", "r", "box_", "mut", "r#type"]);

    let found = |name: &str| places(text, name).collect::<Vec<_>>();
    assert_eq!(found("r"), [4, 14]);
    assert_eq!(found("r#box"), [8]);
    assert!(found("box").is_empty() && found("type").is_empty());
}

#[test]
fn a_name_is_bare_without_its_mark() {
    assert_eq!([bare("r#box"), bare("r"), bare("box_")], ["box", "r", "box_"]);
}
