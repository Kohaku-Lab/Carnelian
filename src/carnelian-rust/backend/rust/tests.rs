//! What a stop says about the functions that led to it.

#[allow(dead_code)]
#[path = "sources/traceback.rs"]
mod traceback;

/// Two classes with the same method, one of them inherited, and a function that calls it.
const MAP: &str = "f shop.crn
n Account.put
n Credit.put
n pay
@ src/program.rs
10 0 4 0 10
20 0 4 1 20
30 0 9 2 30
";

/// The names of the frames of a backtrace with these lines, outermost first. `-` is one of others.
fn names(lines: &[&str]) -> Vec<&'static str> {
    let frames: Vec<_> = lines.iter().map(|line| ("program::f", *line)).collect();
    names_of(&frames)
}

/// The same for functions with these symbols.
fn names_of(frames: &[(&str, &str)]) -> Vec<&'static str> {
    let frame = |(symbol, line): &(&str, &str)| match *line {
        "-" => "   0: core::ops::call
             at core/ops.rs:1:5
"
        .to_owned(),
        line => format!(
            "  12: {symbol}
             at src/program.rs:{line}:5
"
        ),
    };

    let trace: String = frames.iter().map(frame).collect();
    traceback::collect(&trace, MAP).into_iter().map(|(_, _, name)| name).collect()
}

#[test]
fn one_function_for_two_methods_has_the_name_of_the_one_that_was_called() {
    assert_eq!(names(&["20", "10", "30"]), ["pay", "Account.put"]);
    assert_eq!(names(&["-", "20", "10", "-", "30"]), ["pay", "Account.put"]);
}

#[test]
fn a_method_that_calls_the_other_one_keeps_its_frame() {
    assert_eq!(names(&["20", "-", "10", "30"]), ["pay", "Account.put", "Credit.put"]);
    assert_eq!(names(&["10", "10", "30"]), ["pay", "Account.put", "Account.put"]);
}

#[test]
fn a_closure_is_the_same_frame_as_its_function_on_every_platform() {
    let closures = [
        // Linux and macOS, where the debug information of a program may leave the path out.
        "{closure#0}",
        "{closure#12}<alloc::vec::Vec<u8, alloc::alloc::Global>, i64>",
        "shop::put::{closure#0}",
        "<shop::Bag<alloc::vec::Vec<u8>>>::put::<shop::Item>::{closure#0}",
        "shop::put::{{closure}}",
        // Windows.
        "shop::put::closure$0",
        "shop::impl$0::put::closure$0<alloc::vec::Vec<u8,alloc::alloc::Global> >",
    ];

    // Two calls of the function, each with its closure.
    for closure in closures {
        let call = [(closure, "10"), ("", "-"), ("shop::put", "10")];
        let found = names_of(&[&call[..], &call[..], &[("pay", "30")]].concat());
        assert_eq!(found, ["pay", "Account.put", "Account.put"], "{closure}");
    }
}

#[test]
fn a_function_that_takes_a_closure_is_none() {
    let functions = [
        "shop::run::<shop::main::{closure#0}>",
        "shop::run::<shop::main::{closure#0}, i64>",
        "run<shop::main::{closure_env#0}>",
        "shop::run<shop::main::closure_env$0>",
    ];
    for function in functions {
        let found = names_of(&[(function, "10"), (function, "10"), ("pay", "30")]);
        assert_eq!(found, ["pay", "Account.put", "Account.put"], "{function}");
    }
}
