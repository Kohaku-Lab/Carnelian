use finder::{buying, words};

#[test]
fn regex_is_used_without_a_word_about_its_types() {
    assert_eq!(words::find_all("[0-9]+", "1 tea, 23 cups").unwrap(), ["1", "23"]);

    let wrong = words::find_all("(", "").unwrap_err();
    let cause = std::error::Error::source(&wrong).unwrap();
    assert!(cause.to_string().contains("unclosed group"), "{cause}");
}

#[test]
fn a_crate_with_another_name_is_used() {
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    assert_eq!(buying::bill(&names(&["tea", "cup"])).unwrap(), 6.5);
    assert_eq!(buying::bill(&names(&["pot"])).unwrap_err().to_string(), "there is no pot");
    assert_eq!(buying::bill(&[]).unwrap_err().to_string(), "nothing to buy");

    assert_eq!(buying::told(Some("open"), 3), "open tea [4, 2] ['tea', 'cup'] 1 None");
    assert_eq!(buying::told(None, 255), "None tea [256, 2] ['tea', 'cup'] 1 None");
    assert_eq!(buying::names(&names(&["a", ""]), Some("b")), ["a", "b"]);
}

#[test]
#[should_panic(expected = "src/buying.crn:10: 256 does not fit here")]
fn a_number_that_does_not_fit_stops_at_its_line() {
    buying::stock(256);
}
