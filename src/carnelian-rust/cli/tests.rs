use std::fs;
use std::path::PathBuf;

use super::run;

/// The exit code, and what went to stdout and to stderr.
fn ran(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|one| one.to_string()).collect();

    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &mut out, &mut err).unwrap();

    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// An empty temporary folder for one CLI test.
fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carnelian-cli-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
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

#[test]
fn new_creates_program_library_and_python_projects() {
    let root = temp_dir("new-kinds");
    let app = root.join("my-shop");
    let lib = root.join("lib");
    let py = root.join("py-shop");

    let (code, out, err) = ran(&["new", app.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("carnelian run src/my_shop.crn") && out.contains("cargo test"));
    assert!(app.join("Cargo.toml").exists() && app.join("src/my_shop.crn").exists());
    assert!(app.join("src/main.rs").exists() && app.join(".gitignore").exists());
    assert!(!app.join(".git").exists());

    let (code, out, err) = ran(&["new", "--lib", lib.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("cargo test") && !out.contains("carnelian run"));
    assert!(lib.join("src/lib.rs").exists() && lib.join("src/core.crn").exists());

    let (code, out, err) = ran(&["new", py.to_str().unwrap(), "--python"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("maturin develop") && py.join("pyproject.toml").exists());
    assert!(py.join("src/py_shop/__init__.py").exists() && py.join("src/py_shop/_rs.pyi").exists());
    assert!(
        py.join("src/py_shop/py.typed").exists()
            && py.join("src/py-shop-rust/py_shop.crn").exists()
    );

    // Every starter `.crn` file is already formatted cleanly.
    for file in [
        app.join("src/my_shop.crn"),
        lib.join("src/core.crn"),
        py.join("src/py-shop-rust/py_shop.crn"),
    ] {
        let (code, out, err) = ran(&["format", "--check", file.to_str().unwrap()]);
        assert_eq!((code, out.as_str(), err.as_str()), (0, "", ""));
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn new_refuses_existing_folder_and_bad_names() {
    let root = temp_dir("new-refused");
    let existing = root.join("taken");
    fs::create_dir_all(&existing).unwrap();
    fs::write(existing.join("keep.txt"), "ok").unwrap();

    let (code, _, err) = ran(&["new", existing.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(fs::read_to_string(existing.join("keep.txt")).unwrap(), "ok");

    for bad in ["123bad", "bad name", "match", "class", "con", "."] {
        let target =
            if bad == "." { bad.to_owned() } else { root.join(bad).to_string_lossy().into_owned() };
        let (code, _, err) = ran(&["new", &target]);
        assert_eq!(code, 2, "{bad}");
        assert!(!err.is_empty(), "{bad}");
    }
    let _ = fs::remove_dir_all(&root);
}
