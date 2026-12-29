//! Starting a new project with `carnelian new`.

use std::fs;
use std::io;
use std::path::Path;

use crate::cli::run::{Streams, DONE, FAILED};
use crate::source::SourceFile;
use crate::syntax::KEYWORDS;

/// Source of `carnelian` and `carnelian-std` before publication on crates.io.
const SOURCE: &str = r#"{ git = "https://github.com/Kohaku-Lab/Carnelian" }"#;

/// Rust keywords that cannot name a crate or module.
const RUST_KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Python keywords not already in Carnelian's keyword list.
const PYTHON_KEYWORDS: &[&str] = &["async", "await", "global", "nonlocal", "yield"];

/// Reserved file names on Windows.
const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// What kind of project `carnelian new` creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A runnable program.
    Program,
    /// A Rust library.
    Library,
    /// A Rust library with Python bindings.
    Python,
}

/// Creates a new project at `raw` and prints the next commands to run.
pub fn new(raw: &str, kind: Kind, to: &mut Streams) -> io::Result<i32> {
    let (package, ident) = match validate(raw) {
        Ok(names) => names,
        Err(message) => {
            writeln!(to.err, "carnelian: {message}")?;
            return Ok(FAILED);
        }
    };

    let root = Path::new(raw);
    if root.exists() {
        writeln!(to.err, "carnelian: `{raw}` already exists")?;
        return Ok(FAILED);
    }

    let module = module_name(&ident, kind);
    let entries = files(&package, &ident, &module, kind);
    for (relative, content) in entries {
        let target = root.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(target, content)?;
    }

    write!(to.out, "{}", next_steps(raw, &module, kind))?;
    Ok(DONE)
}

/// Checks that `raw` names a valid package and returns `(package_name, identifier)`.
fn validate(raw: &str) -> Result<(String, String), String> {
    if raw.is_empty() || raw.starts_with('-') {
        return Err(format!("`{raw}` is not a valid package name"));
    }

    let Some(package) = Path::new(raw).file_name().and_then(|one| one.to_str()) else {
        return Err(format!("cannot take a package name from `{raw}`"));
    };

    let mut chars = package.chars();
    let starts_ok = chars.next().is_some_and(|one| one.is_ascii_alphabetic());
    let rest_ok = chars.all(|one| one.is_ascii_alphanumeric() || matches!(one, '-' | '_'));
    if !starts_ok || !rest_ok {
        return Err(format!(
            "`{package}` is not a valid package name (start with a letter, then letters, digits, `-`, or `_`)"
        ));
    }

    let ident = package.replace('-', "_");
    if is_reserved(&package.to_ascii_lowercase()) || is_reserved(&ident.to_ascii_lowercase()) {
        return Err(format!("`{package}` is a reserved name and cannot name a package"));
    }
    Ok((package.to_owned(), ident))
}

/// Whether a lowercased name is a Rust, Python, Carnelian, or Windows reserved word.
fn is_reserved(lower: &str) -> bool {
    let is_carnelian = KEYWORDS.iter().any(|word| word.eq_ignore_ascii_case(lower));
    RUST_KEYWORDS.contains(&lower)
        || PYTHON_KEYWORDS.contains(&lower)
        || WINDOWS_RESERVED.contains(&lower)
        || is_carnelian
}

/// The stem of the starter `.crn` file, avoiding collisions with `main.rs` and `lib.rs`.
fn module_name(ident: &str, kind: Kind) -> String {
    match ident {
        "main" | "lib" => match kind {
            Kind::Program => "app".to_owned(),
            Kind::Library | Kind::Python => "core".to_owned(),
        },
        _ => ident.to_owned(),
    }
}

/// Every file to write inside the new project directory.
fn files(package: &str, ident: &str, module: &str, kind: Kind) -> Vec<(String, String)> {
    let program = program_source(package, kind);
    let mut made = vec![
        ("Cargo.toml".to_owned(), manifest(package, kind)),
        ("build.rs".to_owned(), build_script(package, kind)),
        (".gitignore".to_owned(), gitignore(kind).to_owned()),
    ];

    match kind {
        Kind::Program => {
            let entry = format!(
                "//! Entry point for `{package}`.\n\ninclude!(concat!(env!(\"OUT_DIR\"), \"/carnelian.rs\"));\n\nfn main() {{\n    carnelian_tracebacks::install();\n    {module}::main();\n}}\n"
            );
            made.push(("src/main.rs".to_owned(), entry));
            made.push((format!("src/{module}.crn"), program));
        }

        Kind::Library => {
            let lib = format!(
                "//! Library `{package}`.\n\ninclude!(concat!(env!(\"OUT_DIR\"), \"/carnelian.rs\"));\n"
            );
            made.push(("src/lib.rs".to_owned(), lib));
            made.push((format!("src/{module}.crn"), program));
        }

        Kind::Python => {
            let crn_path = format!("src/{package}-rust/{module}.crn");
            let source = SourceFile::new(crn_path.clone(), &program);
            let stub = crate::stubs(&[source]).expect("starter program has valid stubs");

            let lib = format!(
                "//! Native module for `{package}`.\n\ninclude!(concat!(env!(\"OUT_DIR\"), \"/carnelian.rs\"));\n\n#[cfg(feature = \"python\")]\n#[pyo3::pymodule]\nfn _rs(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {{\n    {module}::python::add_to(module)\n}}\n"
            );
            let init = format!(
                "\"\"\"Python package for {package}.\"\"\"\n\nfrom {ident}._rs import greet\n\n__all__ = [\"greet\"]\n"
            );

            made.push(("pyproject.toml".to_owned(), pyproject(package, ident)));
            made.push((format!("src/{package}-rust/lib.rs"), lib));
            made.push((crn_path, program));
            made.push((format!("src/{ident}/__init__.py"), init));
            made.push((format!("src/{ident}/_rs.pyi"), stub));
            made.push((format!("src/{ident}/py.typed"), String::new()));
        }
    }

    made
}

/// The `Cargo.toml` for a new project.
fn manifest(package: &str, kind: Kind) -> String {
    let std_note = "# Dict and Set that keep insertion order, plus optional stdlib crates.";
    match kind {
        Kind::Program | Kind::Library => format!(
            "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{std_note}\ncarnelian-std = {SOURCE}\n\n[build-dependencies]\ncarnelian = {SOURCE}\n"
        ),

        Kind::Python => format!(
            "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\nname = \"_rs\"\npath = \"src/{package}-rust/lib.rs\"\ncrate-type = [\"cdylib\", \"rlib\"]\n\n[features]\npython = [\"dep:pyo3\"]\n\n[dependencies]\n{std_note}\ncarnelian-std = {SOURCE}\npyo3 = {{ version = \"0.30\", features = [\"extension-module\", \"abi3-py310\"], optional = true }}\n\n[build-dependencies]\ncarnelian = {SOURCE}\n"
        ),
    }
}

/// The `pyproject.toml` for a Python project.
fn pyproject(package: &str, ident: &str) -> String {
    format!(
        "[build-system]\nrequires = [\"maturin>=1.9.2,<2\"]\nbuild-backend = \"maturin\"\n\n[project]\nname = \"{package}\"\ndynamic = [\"version\"]\nrequires-python = \">=3.10\"\n\n[tool.maturin]\npython-source = \"src\"\nmodule-name = \"{ident}._rs\"\nfeatures = [\"python\"]\n"
    )
}

/// The `build.rs` for a new project.
fn build_script(package: &str, kind: Kind) -> String {
    let folder = match kind {
        Kind::Python => format!("src/{package}-rust"),
        Kind::Program | Kind::Library => "src".to_owned(),
    };
    format!("fn main() {{\n    carnelian::build(\"{folder}\");\n}}\n")
}

/// The `.gitignore` for a new project.
fn gitignore(kind: Kind) -> &'static str {
    match kind {
        Kind::Python => "/target\n__pycache__/\n*.pyc\n",
        Kind::Program | Kind::Library => "/target\n",
    }
}

/// The starter `.crn` file for a new project.
fn program_source(package: &str, kind: Kind) -> String {
    let greet = "def greet(name: str) -> str:\n    \"\"\"Returns a greeting.\"\"\"\n    return f\"Hello, {name}!\"\n";
    let test = "def test_greet():\n    assert greet(\"world\") == \"Hello, world!\"\n";

    match kind {
        Kind::Program => format!(
            "\"\"\"Entry point for {package}.\"\"\"\n\n\n{greet}\n\ndef main():\n    print(greet(\"{package}\"))\n\n\n{test}"
        ),
        Kind::Library => format!("\"\"\"Core functions for {package}.\"\"\"\n\n\n{greet}\n\n{test}"),
        Kind::Python => format!(
            "\"\"\"Core functions for {package}.\"\"\"\n\nexport greet to python\n\n\n{greet}\n\n{test}"
        ),
    }
}

/// The short next-step commands printed after creating a project.
fn next_steps(raw: &str, module: &str, kind: Kind) -> String {
    let shown = raw.trim_end_matches(['/', '\\']);
    match kind {
        Kind::Program => {
            format!(
                "Created {shown}/\n  cd {shown}\n  carnelian run src/{module}.crn\n  cargo test\n"
            )
        }
        Kind::Library => format!("Created {shown}/\n  cd {shown}\n  cargo test\n"),
        Kind::Python => {
            format!("Created {shown}/\n  cd {shown}\n  cargo test\n  maturin develop\n")
        }
    }
}
