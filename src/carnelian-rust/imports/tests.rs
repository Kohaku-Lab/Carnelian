use super::{Api, Item, Json, Receiver, RustType, Shape, Signature};

#[test]
fn json_is_read_as_it_is() {
    let text = r#" {"a": [1, -2.5, true, null], "b": {"c": "x\"\\\n\u00e9\ud83d\ude00"}, "d": [], "e": {}} "#;
    let json = Json::read(text).unwrap();

    assert_eq!(json.get("a").items()[1], Json::Number(-2.5));
    assert_eq!(json.get("a").items()[2], Json::Bool(true));
    assert_eq!(json.get("b").get("c").text(), "x\"\\\né😀");
    assert_eq!((json.get("d").items(), json.get("nothing")), (&[][..], &Json::Null));
}

#[test]
fn what_is_no_json_is_nothing() {
    for text in ["", "{", "[1,]", "{\"a\"}", "\"a", "1 2", "\"\\ud83d\"", "running 3 tests"] {
        assert_eq!(Json::read(text), None, "{text}");
    }
}

/// What rustdoc writes about a crate with a type, a function, and a module that both are taken from.
const DOC: &str = include_str!("small.json");

/// The type of a crate with this path.
fn type_of<'a>(api: &'a Api, path: &str) -> &'a RustType {
    match &api.items[path] {
        Item::Type(one) => one,
        other => panic!("{other:?}"),
    }
}

/// The API of that crate.
fn api() -> Api {
    Api::read(&[(DOC).to_owned()], "small").unwrap()
}

#[test]
fn an_item_has_the_path_that_a_program_can_use() {
    let paths: Vec<String> = api().items.into_keys().collect();
    assert_eq!(paths, ["small::Bad", "small::Finder", "small::Found", "small::escape"]);
}

/// Whether a type has a trait, as far as the crate says it.
fn has(api: &Api, path: &str, of: &str) -> bool {
    let is_it = |shape: &Shape| matches!(shape, Shape::Type(one, _) if one == path);
    api.impls.iter().any(|one| one.of == of && is_it(&one.target))
}

#[test]
fn a_type_knows_what_it_can_do() {
    let api = api();
    let known = |path: &str| {
        let is_clone = has(&api, path, "std::clone::Clone");
        (is_clone, has(&api, path, "std::error::Error"), type_of(&api, path).borrows)
    };

    assert_eq!(known("small::Finder"), (true, false, false));
    assert_eq!(known("small::Bad"), (false, true, false));
    assert_eq!(known("small::Found"), (true, false, true));
}

#[test]
fn a_signature_is_in_the_words_of_the_language() {
    let api = api();
    let finder = type_of(&api, "small::Finder");
    let of = |path: &str| Shape::Type(path.to_owned(), Vec::new());

    let new = finder.functions["new"].clone().unwrap();
    assert_eq!((new.receiver, new.raises.as_deref()), (None, Some("small::Bad")));
    assert_eq!(new.params, [("text".to_owned(), Shape::Text)]);
    assert_eq!(new.gives, of("small::Finder"));

    let find = finder.functions["find"].clone().unwrap();
    let found = Shape::Maybe(Box::new(of("small::Found")));
    assert_eq!((find.receiver, find.gives), (Some(Receiver::Looks), found));
    assert_eq!((find.lends, find.lends_itself), (vec![0], false));
}

#[test]
fn a_method_says_what_it_does_with_its_value() {
    let api = api();
    let finder = type_of(&api, "small::Finder");
    assert_eq!(finder.functions["reset"].clone().unwrap().receiver, Some(Receiver::Changes));
}

#[test]
fn an_api_is_the_same_after_it_was_written_down() {
    for api in [api(), Api::standard().clone()] {
        assert!(!api.items.is_empty());
        assert_eq!(super::summary::read(&api.summary()), api);
    }
}

/// The signature of a function of the standard library.
fn standard(path: &str, name: &str) -> Signature {
    let api = Api::standard();
    let functions = match &api.items[path] {
        Item::Type(one) => &one.functions,
        Item::Trait(functions) => functions,
        other => panic!("{other:?}"),
    };
    functions[name].clone().unwrap()
}

#[test]
fn the_standard_library_is_known() {
    let now = standard("std::time::Instant", "now");
    assert_eq!(now.gives, Shape::Type("std::time::Instant".to_owned(), Vec::new()));

    let write = standard("std::io::Write", "write_all");
    assert_eq!(write.receiver, Some(Receiver::Changes));
    assert_eq!(write.params, [("buf".to_owned(), Shape::Bytes)]);
    assert_eq!(write.raises.as_deref(), Some("std::io::Error"));

    // `K: Borrow<Q>` is the same type for a program.
    let get = standard("std::collections::HashMap", "get");
    assert_eq!(get.params, [("k".to_owned(), Shape::OpenRef("K".to_owned()))]);
    assert_eq!(get.gives, Shape::Maybe(Box::new(Shape::OpenRef("V".to_owned()))));
}

/// Two crates, of which the first shows all of the second.
const FACADE: [&str; 2] = [
    r#"{"index": {"0": {"id": 0, "visibility": "public", "attrs": [], "name": "front",
        "inner": {"module": {"is_crate": true, "items": [1]}}},
      "1": {"id": 1, "visibility": "public", "attrs": [], "name": null,
        "inner": {"use": {"source": "back", "name": "back", "id": 7, "is_glob": true}}}},
      "paths": {"0": {"path": ["front"]}, "7": {"path": ["back"]}}}"#,
    r#"{"index": {"0": {"id": 0, "visibility": "public", "attrs": [], "name": "back",
        "inner": {"module": {"is_crate": true, "items": [3]}}},
      "3": {"id": 3, "visibility": "public", "attrs": [], "name": "Thing",
        "inner": {"struct": {"generics": {"params": []}, "impls": []}}}},
      "paths": {"0": {"path": ["back"]}, "3": {"path": ["back", "deep", "Thing"]}}}"#,
];

#[test]
fn a_crate_may_show_another_one_as_its_own() {
    assert_eq!(Api::shown_whole(FACADE[0]), ["back"]);
    assert!(Api::shown_whole(FACADE[1]).is_empty());

    let api = Api::read(&FACADE.map(str::to_owned), "front").unwrap();
    assert!(matches!(api.items["front::Thing"], Item::Type(_)));
    assert_eq!(api.known_as["back::deep::Thing"], "front::Thing");
}

#[test]
fn library_exposes_opaque_sqlite_handles() {
    let api = Api::library();
    for path in [
        "carnelian_std::sqlite::Handle",
        "carnelian_std::sqlite::CursorHandle",
        "carnelian_std::sqlite::RawError",
    ] {
        assert!(matches!(api.items.get(path), Some(Item::Type(_))));
        let target = Shape::Type(path.into(), vec![]);
        let has = |of: &str| api.impls.iter().any(|one| one.of == of && one.target == target);
        assert!(has("std::clone::Clone") && has("std::fmt::Debug"));
        assert!(has("std::cmp::PartialEq") && has("std::cmp::Eq"));
    }
}
