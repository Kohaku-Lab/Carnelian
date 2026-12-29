use std::path::PathBuf;

use super::manifest::{build_script, without_carnelian};
use super::modules::include;

#[test]
fn the_folder_is_the_one_that_is_called() {
    let script = |calls: &str| format!("fn main() {{\n    {calls}\n}}\n");
    assert_eq!(build_script(&script("carnelian::build(\"src/a\");")), Some(("src/a", None)));

    let twice = "carnelian::build(\"a\"); carnelian::build(\"b\");";
    let comment = "// carnelian::build(\"a\");";
    let nested = "other(carnelian::build(\"a\"));";
    let chained = "carnelian::build(\"a\").other();";

    for wrong in [
        "",
        "carnelian::build(folder);",
        "carnelian::build(\"a\".trim());",
        twice,
        comment,
        nested,
        chained,
    ] {
        assert_eq!(build_script(&script(wrong)), None, "{wrong}");
    }
}

#[test]
fn a_build_script_keeps_what_else_it_does() {
    let alone = "// Builds.\nfn main() {\n    carnelian::build(\"src\");\n}\n";
    assert_eq!(build_script(alone), Some(("src", None)));
    let compact = "fn main() { carnelian::build(\"src\"); }";
    assert_eq!(build_script(compact), Some(("src", None)));

    let more = "fn main() {\n    other();\n    carnelian::build(\"src\");\n}\n";
    assert_eq!(build_script(more).unwrap().1.unwrap(), "fn main() {\n    other();\n}\n");
    let both = "fn main() { a(); carnelian::build(\r\n  \"src\"\r\n); b(); }\r\n";
    assert_eq!(build_script(both).unwrap().1.unwrap(), "fn main() { a(); b(); }\r\n");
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
