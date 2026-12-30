use std::panic::catch_unwind;

use finder::{buying, edges, words};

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
    assert_eq!(buying::prices(), [0, 12, 4]);
    assert_eq!(buying::packed(), (7, true, 0, false));
    assert_eq!(buying::defaults(), (0, String::new(), 0));
    assert_eq!(buying::boxed(), ("tea".to_owned(), 7, 3, 7));
    assert_eq!(buying::selection(1, 7), (6, true, false));
    assert_eq!(buying::labels(&[0, 255, 7]), (vec![0, 255, 7], vec![7, 255, 0]));
    assert_eq!(buying::bill(&names(&["tea", "cup"])).unwrap(), 6.5);
    assert_eq!(buying::bill(&names(&["pot"])).unwrap_err().to_string(), "there is no pot");
    assert_eq!(buying::bill(&[]).unwrap_err().to_string(), "nothing to buy");

    #[cfg(steps)]
    let (open, none, b) = (&Some("open".to_owned()), &None, &Some("b".to_owned()));
    #[cfg(not(steps))]
    let (open, none, b) = (Some("open"), None, Some("b"));
    assert_eq!(buying::told(open, 3), "open tea [4, 2] ['tea', 'cup'] 1 None");
    assert_eq!(buying::displayed(), "TEA [TEA] [TEA]");
    let printer = finder::printing::named(&String::from("tea"));
    let printed = std::thread::spawn(move || (printer.line(5), printer.line(8)));
    assert_eq!(printed.join().unwrap(), ("5 x tea".to_owned(), "8 x tea".to_owned()));
    assert_eq!(finder::printing::reused("tea"), "tea: 2 / tea: 4");
    let receipt = std::process::Command::new(env!("CARGO_BIN_EXE_receipt"))
        .args([r#"{"item":"tea","count":3}"#, "4"])
        .output()
        .unwrap();
    assert!(receipt.status.success(), "{}", String::from_utf8_lossy(&receipt.stderr));
    assert_eq!(String::from_utf8(receipt.stdout).unwrap().trim(), r#"{"item":"tea","count":12}"#);
    assert_eq!(finder::associated::price(&shop::Slot(shop::Price(5))), 14);
    let csv = b"id,name\n1,Tea\n2,\"Milk, hot\"\n";
    assert_eq!(finder::count_csv::size(), csv.len() as i64);
    assert_eq!(buying::told(none, 255), "None tea [256, 2] ['tea', 'cup'] 1 None");
    assert_eq!(buying::names(&names(&["a", ""]), b), ["a", "b"]);
}

#[test]
#[should_panic(expected = "src/buying.crn:12: 256 does not fit here")]
fn a_number_that_does_not_fit_stops_at_its_line() {
    buying::stock(256);
}

#[test]
fn what_a_value_looks_into_stays_as_it_was() {
    assert_eq!(edges::viewed("t"), "ta ta other");
    assert_eq!(edges::risked(0).unwrap_err().to_string(), "0 is wrong");
}

#[test]
fn a_number_is_right_or_the_program_stops() {
    let said = |call: fn() -> i64| {
        let why = catch_unwind(call).unwrap_err();
        why.downcast::<String>().unwrap().to_string()
    };

    let most = format!("{} does not fit into int", usize::MAX);
    assert_eq!(said(edges::too_many), format!("src/edges.crn:13: {most}"));
    assert_eq!(said(edges::too_many_or_none), format!("src/edges.crn:17: {most}"));
    assert_eq!(said(edges::below_zero), "src/edges.crn:21: -1 does not fit here");
}
