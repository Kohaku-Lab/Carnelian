//! `carnelian explain`: it names every copy that the Rust of a program makes, and no other.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{env, fs};

use carnelian::cli::run;
use carnelian::form::rust::Module;
use carnelian::source::{SourceFile, Span};
use carnelian::{forms, rust, Crates};

/// The folder of the repository.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// What the Rust of a copy looks like.
const COPIES: [&str; 8] = [
    ".clone()",
    ".cloned()",
    ".to_vec()",
    ".to_owned()",
    "str::to_owned",
    "<[_]>::to_vec",
    ".extend_from_slice(",
    ".boxed_",
];

#[test]
fn it_says_what_is_copied_and_why() {
    for name in ["copies", "nothing", "scans"] {
        let folder = Path::new(ROOT).join("tests/corpus/explain").join(name);
        let path = folder.join("main.crn").to_string_lossy().replace('\\', "/");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&["explain".to_owned(), path.clone()], &mut out, &mut err).unwrap();
        assert_eq!((code, err.len()), (0, 0));

        let said = String::from_utf8(out).unwrap().replace(&path, "main.crn");
        let expected = folder.join("expected.txt");
        if env::var_os("CARNELIAN_BLESS").is_some() {
            fs::write(&expected, &said).unwrap();
        }
        let known = fs::read_to_string(&expected).unwrap().replace("\r\n", "\n");
        assert!(known == said, "{name} differs; it says:\n{said}");
    }
}

/// Every `.crn` file below a folder.
fn programs(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            programs(&path, found);
        } else if path.extension().is_some_and(|end| end == "crn") {
            found.push(path);
        }
    }
}

/// Whether a line of Rust copies something. A text that stands there is no copy.
fn copies(line: &str) -> bool {
    if line.trim() == "Box::new(self.clone())" {
        return false;
    }

    let mut line = line.to_owned();
    if line.contains("if ") && line.contains("{ \"") {
        line = line.replace("\" }).to_owned()", "");
    }

    // The last ones are how a type is copied, and stand in no function of the program.
    for known in [
        "\".to_owned()",
        "\".to_vec()",
        "\".as_slice().to_vec()",
        ".as_bytes().to_vec()",
        ".error.clone()",
        "self.as_ref().boxed_",
        "self.boxed_",
    ] {
        line = line.replace(known, "");
    }

    COPIES.iter().any(|copy| line.contains(copy))
}

/// Whether what a line of Rust copies is more than a pointer, as far as its words say that.
fn is_whole(line: &str) -> bool {
    copies(&line.replace(".clone()", "").replace(".cloned()", ""))
}

/// Whether a line of Rust calls a helper that copies some of what it gets, and nothing that is new.
fn may_copy(line: &str) -> bool {
    ["crn::join(", "crn::renew(", "crn::bool_text("].iter().any(|one| line.contains(one))
}

/// The lines from the first to the last one of a part of a file.
fn lines(file: &SourceFile, span: Span) -> BTreeSet<usize> {
    (file.place(span.start).line..=file.place(span.end).line).collect()
}

/// The lines of the program that a line of Rust stands for. `Self { ... }` is all that `__init__` does, and what
/// a function inside of another one does stands for all of it.
fn reach(file: &SourceFile, line: &str, span: Span) -> BTreeSet<usize> {
    let mut all = lines(file, span);
    if line.trim_start().starts_with("Self {") {
        let first = file.place(span.start).line;
        let count = file.text.lines().count();
        all.extend((first..=count).take_while(|at| !file.line(*at).trim().is_empty()));
    }

    let first = file.place(span.start).line;
    let depth = |line: &str| line.len() - line.trim_start().len();
    let head = file.line(first);
    if head.trim_start().starts_with("def ") && depth(head) > 0 {
        let below = (first + 1..=file.text.lines().count()).take_while(|at| {
            file.line(*at).trim().is_empty() || depth(file.line(*at)) > depth(head)
        });
        all.extend(below);
    }
    all
}

/// The name that a line of Rust gives to a text or bytes that stand in the program.
fn text_name(line: &str) -> Option<&str> {
    let (name, value) = line.trim().strip_prefix("let ")?.split_once(": &")?;
    let is_chosen = value.starts_with("str = if ") && value.contains("{ \"");
    let is_written = value.starts_with("str = \"") || value.starts_with("[u8] = b\"");
    (is_chosen || is_written).then_some(name)
}

/// The lines of Rust that copy something, or may do so, each with the lines of the program that it stands for.
fn made(module: &Module, file: &SourceFile) -> Vec<(String, BTreeSet<usize>)> {
    let made = rust(module, file);

    // What the lines of the program became, without helpers and the standard library.
    let is_of_us = |line: &&str| !line.starts_with("mod crn") && !line.contains("mod __crn_std");
    let own: Vec<&str> = made.text.lines().take_while(is_of_us).collect();
    let mut texts: Vec<&str> = own.iter().filter_map(|line| text_name(line)).collect();
    let later =
        own.iter().filter_map(|line| line.trim().strip_prefix("let ")?.strip_suffix(": &str;"));
    texts.extend(later.filter(|name| {
        let puts = own.iter().filter_map(|line| line.trim().strip_prefix(&format!("{name} = ")));
        puts.into_iter().all(|value| value.starts_with('"'))
    }));

    // A name for a text that stands in the program is that text.
    let without = |line: &str| {
        let less = |line: String, name: &&str| {
            line.replace(&format!("{name}.to_owned()"), "").replace(&format!("{name}.to_vec()"), "")
        };
        texts.iter().fold(line.to_owned(), less)
    };
    let own = own.iter().zip(&made.origins).map(|(line, at)| (without(line), at));
    let rows = own.filter(|(line, _)| copies(line) || may_copy(line));
    let rows: Vec<_> = rows.collect();
    let rows = rows.iter().map(|(line, at)| (line.as_str(), at));
    let rows = rows.filter_map(|(line, at)| Some((line, reach(file, line, (**at)?))));

    // Lines of `rust:` are as the program has them, so nothing there is made for it.
    let is_written =
        |line: &str, at: &BTreeSet<usize>| at.iter().any(|at| file.line(*at).contains(line.trim()));
    let rows = rows.filter(|(line, at)| !is_written(line, at));
    rows.map(|(line, at)| (line.to_owned(), at)).collect()
}

/// What is not told of, and what is told of and not there.
fn differences(module: &Module, file: &SourceFile) -> Vec<String> {
    let name = &file.name;
    let made = made(module, file);
    let said: Vec<BTreeSet<usize>> = module
        .copies
        .iter()
        .map(|one| lines(file, module.own_span(one.span, &file.name)))
        .collect();
    let mut wrong = Vec::new();

    for (line, at) in &made {
        let is_asked = at
            .iter()
            .any(|at| file.line(*at).contains("clone(") || file.line(*at).contains(".copy()"));
        let is_new = line.contains("crn::bool_text(");
        if !is_asked && !is_new && is_whole(line) && said.iter().all(|one| one.is_disjoint(at)) {
            wrong.push(format!("{name}:{at:?} not told of: {}", line.trim()));
        }
    }

    for (one, at) in module.copies.iter().zip(&said) {
        if made.iter().all(|(_, line)| line.is_disjoint(at)) {
            wrong.push(format!("{name}:{at:?} no such copy: {one:?}"));
        }
    }
    wrong
}

#[test]
fn it_names_every_copy_of_the_rust_and_no_other() {
    let mut found = Vec::new();
    for name in ["examples", "tests/corpus", "src/carnelian-rust/stdlib"] {
        programs(&Path::new(ROOT).join(name), &mut found);
    }

    let (mut all, mut wrong) = (0, Vec::new());
    for path in found {
        let name = path.to_string_lossy().replace('\\', "/");
        let file = SourceFile::new(name.clone(), &fs::read_to_string(&path).unwrap());
        if let Ok(module) = forms(&file, &mut Crates::near(&name)) {
            wrong.extend(differences(&module, &file));
            all += module.copies.len();
        }
    }

    let some = wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n");
    assert!(wrong.is_empty(), "{} wrong:\n{some}", wrong.len());
    assert!(all > 100, "only {all} copies");
}
