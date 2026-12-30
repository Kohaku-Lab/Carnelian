//! What a project needs and what to tell its author.

use super::{is_listed, Library};
use crate::imports::Json;

/// Paths inside texts and comments do not ask for a crate.
#[test]
fn not_code() {
    let mut library = Library::default();

    library.add(
        r##"
        let _ = "\"carnelian_std::random";
        // carnelian_std::random
        /* /* inside */
        carnelian_std::random */
        let _ = br#"a "
        carnelian_std::random"#;
        my_carnelian_std::random();
        "##,
    );

    assert!(!library.needed);
}

/// Files contribute to one line, with no features for types alone.
#[test]
fn paths() {
    let mut library = Library::default();
    library.add("carnelian_std::Dict::new();");
    assert!(library.needed);
    assert_eq!(library.line("here"), "carnelian-std = { here }");

    library.add("let quote = '\"'; carnelian_std /* here */ ::\nrandom::os_random(1)");
    library.add("use carnelian_std::r#random; use carnelian_std::another;");
    assert_eq!(
        library.line("here"),
        "carnelian-std = { here, features = [\"another\", \"random\"] }"
    );
}

/// Unknown metadata is left to rustc, while an alias and its enabled features are recognised.
#[test]
fn cargo() {
    let mut library = Library::default();
    library.add("carnelian_std::random::os_random(0)");
    assert!(library.repair(&Json::Null).is_none());
    let data = r#"{
        "packages":[{"id":"lib","name":"carnelian-std"}],
        "resolve":{"root":"app","nodes":[
            {"id":"app","deps":[{"name":"alias","pkg":"lib"}]},
            {"id":"lib","features":["indexmap","random"]}
        ]}}
    "#;
    assert!(library.repair(&Json::read(data).unwrap()).is_none());

    let without = Json::read(&data.replace(",\"random\"", "")).unwrap();
    let message = library.repair(&without).unwrap();
    assert!(message.contains("features = [\"indexmap\", \"random\"]"));
}

/// Only what the program itself always has is there to be named.
#[test]
fn listed() {
    assert!(is_listed("[dependencies]\ncarnelian-std = { path = \"std\" }\n"));
    assert!(is_listed("[dependencies]\nregex = \"1\"\ncarnelian-std.path = \"std\"\n"));

    assert!(!is_listed("[build-dependencies]\ncarnelian-std = { path = \"std\" }\n"));
    assert!(!is_listed("[dependencies]\ncarnelian-std = { path = \"std\", optional = true }\n"));
    assert!(!is_listed("[dependencies]\ncarnelian = \"1\"\n"));
}
