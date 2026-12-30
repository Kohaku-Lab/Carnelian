//! Which files a new project gets, and what it may be called.

use std::path::Path;
use std::{fs, io};

use crate::cli::run::{Streams, DONE, FAILED};
use crate::layout::name;
use crate::source::SourceFile;
use crate::syntax::KEYWORDS;

/// Where `carnelian` and `carnelian-std` come from.
const SOURCE: &str = r#"{ git = "https://github.com/Kohaku-Lab/Carnelian" }"#;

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

    let module = match (ident.as_str(), kind) {
        ("main" | "lib", Kind::Program) => "app",
        ("main" | "lib", _) => "core",
        (own, _) => own,
    };
    let named = |text: &str| {
        let text = text.replace("{{PACKAGE}}", &package).replace("{{IDENT}}", &ident);
        text.replace("{{MODULE}}", module).replace("{{SOURCE}}", SOURCE)
    };

    for (path, content) in contents(kind) {
        let target = root.join(named(path));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(target, named(content))?;
    }

    if kind == Kind::Python {
        let source =
            SourceFile::new("greet.crn", &named(include_str!("sources/python/library.crn.txt")));
        let stub = crate::stubs(&[source]).expect("starter program has valid stubs");
        fs::write(root.join(named("src/{{IDENT}}/_rs.pyi")), stub)?;
    }

    write!(to.out, "{}", next_steps(raw, module, kind))?;
    Ok(DONE)
}

/// The path of each file of a new project, and what is in it. Names go where `{{PACKAGE}}`,
/// `{{IDENT}}`, `{{MODULE}}` and `{{SOURCE}}` stand.
fn contents(kind: Kind) -> Vec<(&'static str, &'static str)> {
    match kind {
        Kind::Program => vec![
            ("Cargo.toml", include_str!("sources/rust/Cargo.toml.txt")),
            ("build.rs", include_str!("sources/rust/build.rs.txt")),
            (".gitignore", include_str!("sources/rust/gitignore.txt")),
            ("src/main.rs", include_str!("sources/rust/main.rs.txt")),
            ("src/{{MODULE}}.crn", include_str!("sources/rust/program.crn.txt")),
        ],

        Kind::Library => vec![
            ("Cargo.toml", include_str!("sources/rust/Cargo.toml.txt")),
            ("build.rs", include_str!("sources/rust/build.rs.txt")),
            (".gitignore", include_str!("sources/rust/gitignore.txt")),
            ("src/lib.rs", include_str!("sources/rust/lib.rs.txt")),
            ("src/{{MODULE}}.crn", include_str!("sources/rust/library.crn.txt")),
        ],

        Kind::Python => vec![
            ("Cargo.toml", include_str!("sources/python/Cargo.toml.txt")),
            ("pyproject.toml", include_str!("sources/python/pyproject.toml.txt")),
            ("build.rs", include_str!("sources/python/build.rs.txt")),
            (".gitignore", include_str!("sources/python/gitignore.txt")),
            ("src/{{PACKAGE}}-rust/lib.rs", include_str!("sources/python/lib.rs.txt")),
            ("src/{{PACKAGE}}-rust/{{MODULE}}.crn", include_str!("sources/python/library.crn.txt")),
            ("src/{{IDENT}}/__init__.py", include_str!("sources/python/init.py.txt")),
            ("src/{{IDENT}}/py.typed", ""),
        ],
    }
}

/// The names of the package and of its module in Rust, if `raw` ends with one that both can have.
fn validate(raw: &str) -> Result<(String, String), String> {
    let package = Path::new(raw).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let is_right = package.starts_with(|one: char| one.is_ascii_alphabetic())
        && package.chars().all(|one| one.is_ascii_alphanumeric() || matches!(one, '-' | '_'));
    if !is_right {
        return Err(format!(
            "`{package}` cannot name a package: begin with a letter, then letters, digits, `-` or `_`"
        ));
    }

    let ident = package.replace('-', "_");
    if is_reserved(&ident.to_ascii_lowercase()) {
        return Err(format!("`{package}` means something else already, and cannot name a package"));
    }
    Ok((package, ident))
}

/// Whether a word means something in Rust, Python or Carnelian, or as a file of Windows.
fn is_reserved(word: &str) -> bool {
    let is_device = match word.strip_prefix("com").or(word.strip_prefix("lpt")) {
        Some(number) => matches!(number.as_bytes(), [b'1'..=b'9']),
        None => ["con", "prn", "aux", "nul"].contains(&word),
    };
    let is_word = KEYWORDS.iter().any(|one| one.eq_ignore_ascii_case(word));
    is_device || is_word || name(word) != word || ["global", "nonlocal"].contains(&word)
}

/// The commands that come next.
fn next_steps(raw: &str, module: &str, kind: Kind) -> String {
    let shown = raw.trim_end_matches(['/', '\\']);
    let next = match kind {
        Kind::Program => format!("  carnelian run src/{module}.crn\n  cargo test\n"),
        Kind::Library => "  cargo test\n".to_owned(),
        Kind::Python => "  cargo test\n  maturin develop\n".to_owned(),
    };
    format!("Created {shown}/\n  cd {shown}\n{next}")
}
