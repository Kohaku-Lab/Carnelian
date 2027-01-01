//! `docs/language/grammar.md` says what the parser reads. A short program for each choice in the grammar
//! is read without a mistake, and written again in one form.

mod choices;
mod making;
mod rules;

use carnelian::source::SourceFile;
use carnelian::syntax::tree::Op;
use carnelian::syntax::{format, parse, write, KEYWORDS, MARKS};

use crate::making::programs;
use crate::rules::{pieces, rules};

#[test]
fn what_the_grammar_makes_is_read_and_written_in_one_form() {
    let programs = programs();
    let mut wrong = Vec::new();

    for text in &programs {
        let (module, found) = parse(&SourceFile::new("made.crn", text));
        if let Some(first) = found.first() {
            wrong.push(format!("{} for\n{text}", first.message));
            continue;
        }

        let written = write(&module);
        let (module, _) = parse(&SourceFile::new("written.crn", &written));
        if write(&module) != written {
            wrong.push(format!("{written}\nis not the same twice, from\n{text}"));
        }
    }
    say(wrong, programs.len());
}

#[test]
fn what_the_grammar_makes_is_laid_out() {
    let programs = programs();
    let mut wrong = Vec::new();

    for text in &programs {
        match format(&SourceFile::new("made.crn", text)) {
            Err(why) => wrong.push(format!("{why:?} for\n{text}")),
            Ok(made) => {
                let again = format(&SourceFile::new("again.crn", &made)).ok();
                if again.as_ref() != Some(&made) {
                    wrong.push(format!("not the same twice:\n{made}\nand\n{again:?}"));
                }
            }
        }
    }
    say(wrong, programs.len());
}

/// Fails when something is wrong, and shows the shortest of it.
fn say(mut wrong: Vec<String>, count: usize) {
    assert!(count > 200, "only {count} programs");
    wrong.sort_by_key(String::len);
    let some: Vec<&str> = wrong.iter().take(12).map(String::as_str).collect();
    assert!(
        wrong.is_empty(),
        "{} of {count}; the shortest:\n{}",
        wrong.len(),
        some.join("\n----\n")
    );
}

/// The words that say something only where they stand, and are names elsewhere.
const WORDS: &[&str] = &[
    "match",
    "case",
    "Iterator",
    "fallback",
    "together",
    "self",
    "cls",
    "rust",
    "std",
    "type",
    "distinct",
    "any",
    "view",
    "own",
    "@derive",
    "@staticmethod",
    "@classmethod",
    "@property",
    "export",
    "to",
    "python",
    "release_gil",
];

#[test]
fn the_grammar_names_only_what_there_is() {
    let rules = rules();
    let tokens = [
        "NAME", "INT", "FLOAT", "TEXT", "BYTES", "FORMAT", "TEMPLATE", "RUST", "NEWLINE", "INDENT",
        "DEDENT",
    ];
    let brackets = ["=", ";", "|", "(", ")", "[", "]", "{", "}"];

    for piece in pieces() {
        let known = match piece.strip_prefix('"') {
            Some(word) => {
                let word = word.trim_end_matches('"');
                WORDS.contains(&word) || KEYWORDS.contains(&word) || MARKS.contains(&word)
            }

            None => {
                let name = piece.as_str();
                rules.contains_key(name) || tokens.contains(&name) || brackets.contains(&name)
            }
        };

        assert!(known, "{piece}");
    }
}

#[test]
fn every_operator_is_in_the_grammar() {
    let pieces = pieces();

    for op in Op::ALL {
        assert!(pieces.contains(&format!("\"{}\"", op.mark())), "{op:?}");
    }
}
