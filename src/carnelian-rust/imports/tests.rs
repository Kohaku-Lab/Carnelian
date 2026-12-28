use super::{Api, Item, Json, RustType, Shape};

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
    Api::read(DOC, "small").unwrap()
}

#[test]
fn an_item_has_the_path_that_a_program_can_use() {
    let paths: Vec<String> = api().items.into_keys().collect();
    assert_eq!(paths, ["small::Bad", "small::Finder", "small::Found", "small::escape"]);
}

#[test]
fn a_type_knows_what_it_can_do() {
    let api = api();
    let known = |path: &str| {
        let one = type_of(&api, path);
        (one.is_clone, one.is_error, one.borrows)
    };

    assert_eq!(known("small::Finder"), (true, false, false));
    assert_eq!(known("small::Bad"), (false, true, false));
    assert_eq!(known("small::Found"), (true, false, true));
}

#[test]
fn a_signature_is_in_the_words_of_the_language() {
    let api = api();
    let finder = type_of(&api, "small::Finder");

    let new = finder.functions["new"].clone().unwrap();
    assert_eq!((new.is_method, new.raises.as_deref()), (false, Some("small::Bad")));
    assert_eq!(new.params, [("text".to_owned(), Shape::Text)]);
    assert_eq!(new.gives, Shape::Type("small::Finder".to_owned()));

    let find = finder.functions["find"].clone().unwrap();
    let found = Shape::Type("small::Found".to_owned());
    assert_eq!((find.is_method, find.gives), (true, Shape::Maybe(Box::new(found))));
    assert_eq!((find.lends, find.lends_itself), (vec![0], false));
}

#[test]
fn what_cannot_be_called_says_why() {
    let api = api();
    let finder = type_of(&api, "small::Finder");
    let why = |name: &str| finder.functions[name].clone().unwrap_err();

    assert_eq!(why("replace"), "it takes a type that is chosen by the call");
    assert_eq!(why("reset"), "it changes or uses up the value it is called on");
}
