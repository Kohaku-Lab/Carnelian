use super::messages::Json;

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
