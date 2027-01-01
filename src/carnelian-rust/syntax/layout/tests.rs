use super::{format, NoLayout};
use crate::source::SourceFile;

/// A program as it is laid out, which has to stay so.
fn laid_out(text: &str) -> String {
    let once = format(&SourceFile::new("test.crn", text)).unwrap();
    let twice = format(&SourceFile::new("test.crn", &once)).unwrap();
    assert_eq!(once, twice);
    once
}

#[test]
fn spaces_are_where_they_belong() {
    let text = "def f( a:int,b : list[ int ]=[ ] )->int raise  Bad,Worse:\n  x=a+-b[ 0 ]*2**a  #note\n  return g(x,key =x)[1 :len( b )]\n";
    let made = "def f(a: int, b: list[int] = []) -> int raise Bad, Worse:\n    x = a + -b[0] * 2**a  # note\n    return g(x, key=x)[1 : len(b)]\n";
    assert_eq!(laid_out(text), made);
}

#[test]
fn fallback_is_a_keyword_only_after_a_value() {
    let text = "def fallback(x: int):
    a = pair(x) fallback (1, 2)
    b = load(x) fallback [1, 2]
    c = load(x) fallback {2, 3}
    d = parse(x) + 1 fallback -1
    e = parse(x) if ready else x fallback -2
    f = parse(x) fallback fallback(x)
    return fallback[0] - 1
";
    assert_eq!(laid_out(text), text);
}

#[test]
fn a_block_has_lines_of_its_own_and_a_value_does_not() {
    let text = "def f(a: int) -> int:\n    if a: return 1\n    else: pass\n    return match a:\n        case 1: 2\n        case _: 3\n";
    let made = "def f(a: int) -> int:\n    if a:\n        return 1\n    else:\n        pass\n    return match a:\n        case 1: 2\n        case _: 3\n";
    assert_eq!(laid_out(text), made);
}

#[test]
fn rust_and_comments_stay() {
    let text = "def f() -> int:\n  rust:\n      let a = \"\n x\";\n\n        a.len()  // b\n\n\n# one\n#two\ndef g():\n  pass\n  # inside\n# outside\n";
    let made = "def f() -> int:\n    rust:\n        let a = \"\n x\";\n\n          a.len()  // b\n\n\n# one\n# two\ndef g():\n    pass\n    # inside\n\n\n# outside\n";
    assert_eq!(laid_out(text), made);
}

#[test]
fn a_program_with_a_mistake_is_left_alone() {
    let wrong = format(&SourceFile::new("test.crn", "def f(:\n"));
    assert!(matches!(wrong, Err(NoLayout::Wrong(found)) if !found.is_empty()));
}

#[test]
fn adjacent_texts_stay_spaced_and_split_when_wide() {
    let short = "def f() -> str:\n    return \"hello \"'world'\n";
    assert_eq!(laid_out(short), "def f() -> str:\n    return \"hello \" \"world\"\n");

    let a = "a".repeat(60);
    let b = "b".repeat(60);
    let wide = format!("def f() -> str:\n    return \"{a}\" \"{b}\"\n");
    let expected =
        format!("def f() -> str:\n    return (\n        \"{a}\"\n        \"{b}\"\n    )\n");
    assert_eq!(laid_out(&wide), expected);
}
