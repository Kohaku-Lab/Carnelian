//! `docs/language/grammar.md` says what the parser reads: programs made from the grammar are read
//! without a mistake, and written again in one form.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use carnelian::source::SourceFile;
use carnelian::syntax::tree::Op;
use carnelian::syntax::{format, parse, write, NoLayout, KEYWORDS, MARKS};

/// How many programs are made.
const PROGRAMS: u64 = 2000;
/// How deep rules may stand in each other before only the simplest way is taken.
const DEEPEST: usize = 14;

/// The right side of a rule.
#[derive(Debug)]
enum Form {
    /// `"def"`
    Quoted(String),
    /// Another rule, or a token such as `NAME`.
    Named(String),
    /// One thing after the other.
    Row(Vec<Form>),
    /// `a | b`; the first is the simplest.
    Either(Vec<Form>),
    /// `[ a ]`
    Maybe(Box<Form>),
    /// `{ a }`
    Repeat(Box<Form>),
}

/// The grammar as pieces of text, without its frame.
fn pieces() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/language/grammar.md");
    let text = fs::read_to_string(path).unwrap();
    let grammar = text.split("```ebnf").nth(1).unwrap().split("```").next().unwrap();

    grammar.split_whitespace().map(str::to_owned).collect()
}

/// The rules by their names.
fn rules() -> HashMap<String, Form> {
    let pieces = pieces();

    pieces
        .split(|piece| piece == ";")
        .filter(|rule| !rule.is_empty())
        .map(|rule| {
            assert_eq!(rule[1], "=", "{rule:?}");
            let mut rest = &rule[2..];
            (rule[0].clone(), either(&mut rest))
        })
        .collect()
}

/// Reads ways with `|` between them, up to a closing bracket.
fn either(rest: &mut &[String]) -> Form {
    let mut ways = vec![Vec::new()];

    while let Some((piece, after)) = rest.split_first() {
        if [")", "]", "}"].contains(&piece.as_str()) {
            break;
        }
        *rest = after;

        let form = match piece.as_str() {
            "|" => {
                ways.push(Vec::new());
                continue;
            }

            "(" => inside(rest),
            "[" => Form::Maybe(Box::new(inside(rest))),
            "{" => Form::Repeat(Box::new(inside(rest))),

            quoted if quoted.starts_with('"') => Form::Quoted(quoted.trim_matches('"').to_owned()),
            name => Form::Named(name.to_owned()),
        };
        ways.last_mut().unwrap().push(form);
    }

    Form::Either(ways.into_iter().map(Form::Row).collect())
}

/// Reads what stands in brackets, and the closing one.
fn inside(rest: &mut &[String]) -> Form {
    let form = either(rest);
    *rest = &rest[1..];
    form
}

/// Makes a program from the grammar; the same seed makes the same one.
struct Maker<'a> {
    rules: &'a HashMap<String, Form>,
    seed: u64,
    text: String,
    /// How deep the blocks around the next line are.
    blocks: usize,
}

impl Maker<'_> {
    /// A number below `most`.
    fn pick(&mut self, most: usize) -> usize {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.seed >> 33) as usize % most
    }

    /// Writes one way to follow a form.
    fn follow(&mut self, form: &Form, deep: usize) {
        match form {
            Form::Quoted(word) => self.word(word),
            Form::Named(name) => self.named(name, deep),
            Form::Row(all) => all.iter().for_each(|one| self.follow(one, deep)),

            Form::Either(ways) => {
                let way = if deep > DEEPEST { 0 } else { self.pick(ways.len()) };
                self.follow(&ways[way], deep);
            }

            Form::Maybe(one) => {
                if deep <= DEEPEST && self.pick(2) == 0 {
                    self.follow(one, deep);
                }
            }
            Form::Repeat(one) => {
                let times = if deep > DEEPEST { 0 } else { self.pick(3) };
                (0..times).for_each(|_| self.follow(one, deep));
            }
        }
    }

    /// Writes a token, or follows the rule with this name.
    fn named(&mut self, name: &str, deep: usize) {
        match name {
            "NAME" => self.one_of(&["a", "total", "_x1", "名字"]),
            "INT" => {
                let number = self.pick(2000);
                match number.is_multiple_of(9) {
                    true => self.word(&format!("{number:#x}")),
                    false => self.word(&number.to_string()),
                }
            }
            "FLOAT" => self.one_of(&["1.5", "0.25", "2e3"]),

            "TEXT" => {
                let several = "\"\"\"a\n\n  b\"\"\"";
                self.one_of(&[r#""a""#, r#"'b "c"'"#, r#""\n\\\x41\u1234""#, several]);
            }
            "BYTES" => self.one_of(&[r#"b"a\n""#, r#"b'\xff'"#]),
            "FORMAT" => {
                self.one_of(&[r#"f"a {b} {{c}}""#, r#"f'{a["b"]:.2f}{ {1: 2}[1] }'"#, r#"f"""#]);
            }

            "RUST" => {
                let space = "    ".repeat(self.blocks + 1);
                self.text += &format!("{space}let c = '\"'; // :\n\n{space}  x\n");
            }

            "NEWLINE" => self.text.push('\n'),
            "INDENT" => self.blocks += 1,
            "DEDENT" => self.blocks -= 1,

            rule => {
                let rules = self.rules;
                self.follow(&rules[rule], deep + 1);
            }
        }
    }

    /// Writes one of these words.
    fn one_of(&mut self, words: &[&str]) {
        let at = self.pick(words.len());
        self.word(words[at]);
    }

    /// Writes a word, with the space that belongs before it.
    fn word(&mut self, word: &str) {
        if self.text.is_empty() || self.text.ends_with('\n') {
            self.text += &"    ".repeat(self.blocks);
        } else {
            self.text.push(' ');
        }
        self.text += word;
    }
}

#[test]
fn the_parser_reads_what_the_grammar_makes() {
    let rules = rules();

    for seed in 0..PROGRAMS {
        let mut maker = Maker { rules: &rules, seed, text: String::new(), blocks: 0 };
        maker.named("module", 0);
        let text = maker.text;

        let (module, found) = parse(&SourceFile::new("made.crn", &text));
        assert!(found.is_empty(), "{found:?} in\n{text}");

        let written = write(&module);
        let (module, _) = parse(&SourceFile::new("written.crn", &written));
        assert_eq!(write(&module), written, "from\n{text}");
    }
}

#[test]
fn what_the_grammar_makes_is_laid_out() {
    let rules = rules();
    let mut wrong = Vec::new();

    // They are far longer than what anybody writes, so a part of them is enough.
    for seed in (0..PROGRAMS).step_by(10) {
        let mut maker = Maker { rules: &rules, seed, text: String::new(), blocks: 0 };
        maker.named("module", 0);

        let text = maker.text;
        match format(&SourceFile::new("made.crn", &text)) {
            Err(NoLayout::Changed(before, after)) => {
                wrong.push(format!("{before}\n  is then\n{after}"));
            }
            Err(why) => wrong.push(format!("{why:?} for\n{text}")),

            Ok(made) => {
                let again = format(&SourceFile::new("again.crn", &made)).ok();
                if again.as_ref() != Some(&made) {
                    wrong.push(format!("not the same twice:\n{made}\nand\n{again:?}"));
                }
            }
        }
    }

    wrong.sort_by_key(String::len);
    let some: Vec<&str> = wrong.iter().take(12).map(String::as_str).collect();
    assert!(wrong.is_empty(), "{} programs; the shortest:\n{}", wrong.len(), some.join("\n----\n"));
}

/// The words that say something only where they stand, and are names elsewhere.
const WORDS: [&str; 10] =
    ["self", "rust", "std", "type", "any", "@derive", "export", "to", "python", "release_gil"];

#[test]
fn the_grammar_names_only_what_there_is() {
    let rules = rules();
    let tokens =
        ["NAME", "INT", "FLOAT", "TEXT", "BYTES", "FORMAT", "RUST", "NEWLINE", "INDENT", "DEDENT"];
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
