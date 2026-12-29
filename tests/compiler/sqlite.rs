//! Integration tests for `std.sqlite` Cargo projects, `eject`, and private-runtime isolation.

use std::fs;
use std::path::Path;
use std::process::Command;

use carnelian::source::SourceFile;
use carnelian::{compile_with, Crates};

/// Runs a command in `folder` and returns its standard output.
fn output(folder: &Path, program: &str, args: &[&str]) -> String {
    let ran = Command::new(program).args(args).current_dir(folder).output().unwrap();
    assert!(ran.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).unwrap().replace("\r\n", "\n")
}

#[test]
fn sqlite_works_in_cargo_projects_and_survives_eject() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("sqlite_project");
    let src = folder.join("src");
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(&src).unwrap();

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let std_crate = root.join("src/carnelian-std");
    let manifest = format!(
        "[package]\nname = \"sqlite_project\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [workspace]\n\n[dependencies]\n\
         carnelian-std = {{ path = {std_crate:?}, features = [\"sqlite\"] }}\n\n\
         [build-dependencies]\ncarnelian = {{ path = {root:?} }}\n"
    );
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();
    fs::write(folder.join("build.rs"), "fn main() {\n    carnelian::build(\"src\");\n}\n").unwrap();

    let include = "include!(concat!(env!(\"OUT_DIR\"), \"/carnelian.rs\"));\n";
    let main = format!("{include}fn main() {{ app::main() }}\n");
    fs::write(src.join("main.rs"), main).unwrap();

    let app = [
        "from std.sqlite import Value, connect\n",
        "def main():",
        "    conn = connect(\":memory:\") or stop",
        "    cur = conn.cursor() or stop",
        "    cur.execute(\"create table t (v integer)\") or stop",
        "    cur.execute(\"insert into t values (?)\", [Value.Int(7)]) or stop",
        "    cur.execute(\"select v from t\") or stop",
        "    rows = cur.fetchall() or stop",
        "    print(rows[0][0])\n",
    ]
    .join("\n");

    fs::write(src.join("app.crn"), app).unwrap();

    let cli = |args: &[&str]| output(&folder, env!("CARGO_BIN_EXE_carnelian"), args);
    let run = || output(&folder, env!("CARGO"), &["run", "--offline", "--quiet"]);
    assert_eq!(cli(&["check", "src/app.crn"]), "");
    assert_eq!(cli(&["run", "src/app.crn"]), "7\n");
    assert_eq!(run(), "7\n");

    cli(&["eject"]);
    let ejected = fs::read_to_string(folder.join("Cargo.toml")).unwrap();
    assert!(!ejected.contains("[build-dependencies]"));
    assert!(ejected.contains("carnelian-std"));
    fs::remove_file(src.join("app.crn")).unwrap();
    assert_eq!(run(), "7\n");
}

#[test]
fn user_code_cannot_import_private_sqlite_runtime() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("private_sqlite");
    let src = folder.join("src");
    fs::create_dir_all(&src).unwrap();
    let manifest = "[package]\nname = \"private\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
                    [workspace]\n";
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();
    fs::write(src.join("lib.rs"), "").unwrap();

    let file = SourceFile::new("main.crn", "from rust.carnelian_std.sqlite import Handle\n");
    let found = compile_with(&file, &mut Crates::of(&folder)).unwrap_err();
    assert_eq!(found[0].message, "this project does not use the crate `carnelian_std`");
}
