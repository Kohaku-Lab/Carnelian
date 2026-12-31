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
    let frame = |line: &&str| match *line {
        "-" => "   0: core::ops::call
             at core/ops.rs:1:5
"
        .to_owned(),
        line => format!(
            "   0: program::f
             at src/program.rs:{line}:5
"
        ),
    };

    let trace: String = lines.iter().map(frame).collect();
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
