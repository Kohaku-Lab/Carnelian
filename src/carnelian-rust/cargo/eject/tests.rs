use std::path::PathBuf;

use super::manifest::{called_folder, without_call, without_carnelian};
use super::modules::include;

#[test]
fn the_folder_is_the_one_that_is_called() {
    let script = |calls: &str| format!("fn main() {{\n    {calls}\n}}\n");
    assert_eq!(called_folder(&script("carnelian::build(\"src/a\");")), Some("src/a"));

    let twice = "carnelian::build(\"a\"); carnelian::build(\"b\");";
    for wrong in ["", "carnelian::build(folder);", "carnelian::build(\"a\".trim());", twice] {
        assert_eq!(called_folder(&script(wrong)), None, "{wrong}");
    }
}

#[test]
fn a_build_script_keeps_what_else_it_does() {
    let alone = "// Builds.\nfn main() {\n    carnelian::build(\"src\");\n}\n";
    assert_eq!(without_call(alone), None);

    let more = "fn main() {\n    other();\n    carnelian::build(\"src\");\n}\n";
    assert_eq!(without_call(more).unwrap(), "fn main() {\n    other();\n}\n");
}

#[test]
fn a_manifest_loses_nothing_else() {
    let head = "[package]\nname = \"a\"\n";
    let left = |more: &str| without_carnelian(&format!("{head}\n{more}"));

    let alone = "[build-dependencies]\ncarnelian = \"0.1\"\n\n[features]\nx = []\n";
    assert_eq!(left(alone).unwrap(), format!("{head}\n[features]\nx = []\n"));
    let table = "[build-dependencies.carnelian]\nversion = \"0.1\"\n";
    assert_eq!(left(table).unwrap(), head);

    let beside = "[build-dependencies]\ncarnelian.workspace = true\ncc = \"1\"\n";
    assert_eq!(left(beside).unwrap(), format!("{head}\n[build-dependencies]\ncc = \"1\"\n"));
    assert_eq!(left("[build-dependencies]\ncarnelian-other = \"1\"\n"), None);
}

#[test]
fn an_include_says_its_folder() {
    let line = "include!(concat!(env!(\"OUT_DIR\"), \"/a/b/carnelian.rs\"));";
    let text = format!("include!(\"other.rs\");\n{line}\n");

    let (start, end, folder) = include(&text).unwrap();
    assert_eq!((&text[start..end], folder), (line, PathBuf::from("a/b")));
    assert_eq!(include("include!(\"carnelian.rs\");"), None);
}
