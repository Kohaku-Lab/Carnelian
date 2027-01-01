use super::{primitive, Api, Item, Json, PointerBytes, Receiver, RustType, Shape, Signature};

#[test]
fn byte_shapes_follow_the_target() {
    for len in [4, 8] {
        let target = PointerBytes::new(move || Ok(len));
        let read = primitive("usize", "from_be_bytes", &target).unwrap().unwrap();
        let write = primitive("usize", "to_ne_bytes", &target).unwrap().unwrap();
        let bytes = Shape::Array { len, borrowed: false };
        assert_eq!(write.gives, bytes);
        assert_eq!(read.takes, [bytes]);
    }
}

#[test]
fn fixed_widths_need_no_target_query() {
    let target = PointerBytes::new(|| Err("unknown target".to_owned()));
    let read = primitive("u32", "from_le_bytes", &target).unwrap().unwrap();
    assert_eq!(read.takes, [Shape::Array { len: 4, borrowed: false }]);
    assert!(primitive("usize", "count_ones", &target).unwrap().is_ok());
    assert!(primitive("usize", "to_le_bytes", &target).unwrap().is_err());
}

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
        (is_clone, has(&api, path, "std::error::Error"), type_of(&api, path).lifetimes > 0)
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
    assert_eq!(find.borrowed_inputs(), [1]);
    assert_eq!((find.receiver, find.gives), (Some(Receiver::Looks), found));
    assert_eq!((find.lends, find.lends_itself), (vec![0], false));
}

#[test]
fn loans_count_the_receiver_only_for_methods() {
    let mut signature = type_of(&api(), "small::Finder").functions["find"].clone().unwrap();
    signature.lends_itself = true;
    assert_eq!(signature.borrowed_inputs(), [0, 1]);
    signature.receiver = None;
    signature.lends_itself = false;
    assert_eq!(signature.borrowed_inputs(), [0]);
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

#[test]
fn a_handler_keeps_the_extractors_and_state_distinct() {
    let text = "fn web::listen none 0 0 1 f handler open T open S () Box<dyn_Any+Send> 0 -\n";
    let api = super::summary::read(text);
    let Item::Function(Ok(sig)) = &api.items["web::listen"] else { panic!() };
    let Shape::Handler(tuple, state) = &sig.params[0].1 else { panic!() };

    assert_eq!(**tuple, Shape::Open("T".to_owned()));
    assert_eq!(**state, Shape::Open("S".to_owned()));
    assert_eq!(sig.raises.as_deref(), Some(super::PANIC_ERROR));
    assert_eq!(api.summary(), text);
}

/// The signature of a function of the standard library.
fn standard(path: &str, name: &str) -> Signature {
    let api = Api::standard();
    let functions = match &api.items[path] {
        Item::Type(one) => &one.functions,
        Item::Trait(one) => &one.functions,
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

/// A crate that takes a writer and returns an I/O result.
const IO: &str = r#"{"index":{
    "0":{"id":0,"visibility":"public","name":"out",
        "inner":{"module":{"is_crate":true,"items":[1]}}},
    "1":{"id":1,"visibility":"public","name":"save","inner":{"function":{
        "generics":{"params":[{"name":"W","kind":{"type":{"bounds":[
            {"trait_bound":{"trait":{"path":"Write","id":2},"modifier":"none"}}]}}}]},
        "sig":{"inputs":[["writer",{"generic":"W"}]],"output":{"resolved_path":{
            "path":"io::Result","id":3,"args":{"angle_bracketed":{"args":[{"type":{"tuple":[]}}]}}}}}
    }}}},"paths":{"0":{"path":["out"]},"1":{"path":["out","save"]},
        "2":{"path":["std","io","Write"]},"3":{"path":["std","io","error","Result"]}}}"#;

#[test]
fn io_signatures_use_public_paths_regardless_of_where_rust_defines_them() {
    let read = |text| Api::read(&[text], "out").unwrap().items.remove("out::save").unwrap();
    let old = read(IO.to_owned());
    let Item::Function(Ok(sig)) = &old else { panic!("{old:?}") };
    assert_eq!(sig.raises.as_deref(), Some("std::io::Error"));
    assert_eq!(sig.open[0].traits, ["std::io::Write"]);

    let moved = IO
        .replace(r#""std","io","Write""#, r#""core","io","write","Write""#)
        .replace(r#""std","io","error""#, r#""core","io","error""#);
    assert_eq!(read(moved.clone()), old);
    assert_ne!(read(moved.replace(r#""core","io","error""#, r#""other","io","error""#)), old);
    assert_ne!(read(moved.replace(r#""core","io","write""#, r#""core","other","write""#)), old);

    let reader = IO.replace("Write", "Read");
    let moved = reader.replace(r#""std","io","Read""#, r#""alloc","io","read","Read""#);
    assert_eq!(read(moved), read(reader));
}

#[test]
fn never_is_the_type_of_an_impossible_error() {
    let never = IO.replace(r#"{"tuple":[]}"#, r#"{"primitive":"never"}"#);
    let api = Api::read(&[never], "out").unwrap();
    let Item::Function(Ok(sig)) = &api.items["out::save"] else { panic!() };
    assert_eq!(sig.gives, Shape::Type("std::convert::Infallible".to_owned(), Vec::new()));
}

#[test]
fn iterator_storage_distinguishes_a_reference_in_a_type_from_a_borrowed_item() {
    let text = Shape::TypeRef("Text".into(), vec![]);
    assert!(!text.has_borrowed_argument());
    let borrowed = Shape::Maybe(Box::new(Shape::Text));
    assert!(Shape::TypeRef("Wrapper".into(), vec![borrowed]).has_borrowed_argument());
    let slice = Shape::Items(Box::new(Shape::Int("i64".into())));
    assert!(Shape::Type("Wrapper".into(), vec![slice]).has_borrowed_argument());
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
    assert_eq!(Api::re_exports(FACADE[0]), ["back"]);
    assert!(Api::re_exports(FACADE[1]).is_empty());

    let api = Api::read(&FACADE.map(str::to_owned), "front").unwrap();
    assert!(matches!(api.items["front::Thing"], Item::Type(_)));
    assert_eq!(api.known_as["back::deep::Thing"], "front::Thing");
}

#[test]
fn a_re_export_exposes_only_the_public_name() {
    let front = r#"{"index":{"0":{"id":0,"visibility":"public","attrs":[],"name":"front",
        "inner":{"module":{"is_crate":true,"items":[1,2]}}},
      "1":{"id":1,"visibility":"public","attrs":[],"name":null,
        "inner":{"use":{"source":"back::Thing","name":"Label","id":7,"is_glob":false}}},
      "2":{"id":2,"visibility":"default","attrs":[],"name":null,
        "inner":{"use":{"source":"other::Hidden","name":"Hidden","id":8,"is_glob":false}}}},
      "paths":{"0":{"path":["front"]},"7":{"path":["back","deep","Thing"],"kind":"struct"},
        "8":{"path":["other","Hidden"],"kind":"enum"}}}"#;

    assert_eq!(Api::re_exports(front), ["back"]);
    let api = Api::read(&[front.to_owned(), FACADE[1].to_owned()], "front").unwrap();
    assert_eq!(api.known_as["back::deep::Thing"], "front::Label");
    assert!(matches!(api.items["front::Label"], Item::Type(_)));
    assert!(!api.items.contains_key("front::Thing"));
    assert!(!api.items.contains_key("front::Hidden"));
}
