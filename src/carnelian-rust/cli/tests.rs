use super::run;

/// The exit code, and what went to stdout and to stderr.
fn ran(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|one| one.to_string()).collect();

    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &mut out, &mut err).unwrap();

    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

#[test]
fn version_goes_to_stdout() {
    let expected = format!("carnelian {}\n", crate::VERSION);
    assert_eq!(ran(&["--version"]), (0, expected, String::new()));
}

#[test]
fn an_unknown_command_fails_and_says_which() {
    let (code, out, err) = ran(&["biuld", "x"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("`biuld x`"), "{err}");
}
