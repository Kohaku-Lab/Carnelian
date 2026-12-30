//! Paths from further in.

use crate::backend::rust::declarations::detached::paths::deeper;

#[test]
fn only_the_beginning_of_a_path_goes_further_up() {
    // `^` stands for one module further up.
    let cases = [
        ("^a::B", "^^^a::B"),
        ("x(^^a::f)", "x(^^^^a::f)"),
        ("Vec<^A>", "Vec<^^^A>"),
        ("crate::super_::a", "crate::super_::a"),
        (r#"f("^a \" ^b")"#, r#"f("^a \" ^b")"#),
        ("// ^a\n^b", "// ^a\n^^^b"),
        (r#"f('"', ^a, '"')"#, r#"f('"', ^^^a, '"')"#),
        (r"f('\'', ^a)", r"f('\'', ^^^a)"),
        ("&'a ^A<'a>", "&'a ^^^A<'a>"),
    ];

    for (given, wanted) in cases {
        let [given, wanted] = [given, wanted].map(|text| text.replace('^', "super::"));
        assert_eq!(deeper(&given, 2), wanted);
    }
}
