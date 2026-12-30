//! Paths from further in.

use crate::backend::rust::declarations::detached::paths::deeper;

#[test]
fn only_the_beginning_of_a_path_goes_further_up() {
    let cases = [
        ("super::a::B", "super::super::super::a::B"),
        ("x(super::super::a::f)", "x(super::super::super::super::a::f)"),
        ("Vec<super::A>", "Vec<super::super::super::A>"),
        ("crate::super_::a", "crate::super_::a"),
        (r#"f("super::a \" super::b")"#, r#"f("super::a \" super::b")"#),
        ("// super::a\nsuper::b", "// super::a\nsuper::super::super::b"),
        (r#"f('"', super::a, '"')"#, r#"f('"', super::super::super::a, '"')"#),
        (r"f('\'', super::a)", r"f('\'', super::super::super::a)"),
        ("&'a super::A<'a>", "&'a super::super::super::A<'a>"),
    ];
    for (given, wanted) in cases {
        assert_eq!(deeper(given, 2), wanted);
    }
}
