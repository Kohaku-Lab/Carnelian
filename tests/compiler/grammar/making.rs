//! The shortest text for a choice of the grammar.

use std::collections::HashMap;

use crate::choices::{place, ways_of, Choice, Grammar, TOKENS};
use crate::rules::Form;

/// The choice that is to come in a text, with the way there from every rule.
type Goal<'a> = Option<(Choice, &'a HashMap<&'a str, usize>)>;

/// Writes the shortest text with a certain choice in it.
struct Maker<'a> {
    grammar: &'a Grammar,
    text: String,
    /// How deep the blocks around the next line are.
    blocks: usize,
}

impl Maker<'_> {
    /// Writes a form, by the way that leads to the goal.
    fn follow(&mut self, form: &Form, goal: Goal) {
        let (next, goal) = match goal {
            Some((choice, _)) if choice.place == place(form) => (Some(choice.way), None),
            _ => (None, goal),
        };

        match form {
            Form::Quoted(word) => self.word(word),
            Form::Named(name) => self.named(name, goal),
            Form::Row(all) => {
                let nearest = self.nearest(all, goal);
                for (at, one) in all.iter().enumerate() {
                    self.follow(one, if nearest == Some(at) { goal } else { None });
                }
            }

            Form::Either(ways) => {
                let nearest = || self.nearest(ways, goal);
                let way = next.or_else(nearest).unwrap_or_else(|| self.grammar.shortest(ways));
                self.follow(&ways[way], goal);
            }
            Form::Maybe(one) => {
                if next.is_some() || self.nearest(std::slice::from_ref(one), goal).is_some() {
                    self.follow(one, goal);
                }
            }

            Form::Repeat(one) => {
                if next.is_some() || self.nearest(std::slice::from_ref(one), goal).is_some() {
                    self.follow(one, goal);
                }
                if next.is_some() {
                    self.follow(one, None);
                }
            }
        }
    }

    /// Which of several forms leads to the next goal by the shortest way.
    fn nearest(&self, forms: &[Form], goal: Goal) -> Option<usize> {
        let (choice, far) = goal?;
        let steps = |(at, form)| Some((self.grammar.steps(form, choice, far)?, at));
        forms.iter().enumerate().filter_map(steps).min().map(|(_, at)| at)
    }

    /// Writes a token, or follows the rule with this name.
    fn named(&mut self, name: &str, goal: Goal) {
        if let Some(token) = TOKENS.iter().find(|token| token.0 == name) {
            let next = goal.filter(|(choice, _)| ways_of(token).contains(choice));
            return self.word(token.1[next.map_or(0, |(choice, _)| choice.way)]);
        }

        match name {
            "RUST" => {
                let space = "    ".repeat(self.blocks + 1);
                self.text += &format!("{space}let c = '\"'; // :\n\n{space}  x\n");
            }
            "NEWLINE" => self.text.push('\n'),
            "INDENT" => self.blocks += 1,
            "DEDENT" => self.blocks -= 1,
            rule => self.follow(&self.grammar.rules[rule], goal),
        }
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

/// A program for each choice of the grammar.
pub fn programs() -> Vec<String> {
    let grammar = Grammar::new();
    let all = grammar.choices("module");
    let ways: Vec<_> = all.iter().map(|choice| grammar.ways_to(*choice)).collect();
    let goals: Vec<_> = all.iter().copied().zip(&ways).collect();

    let write = |goal: Goal| {
        let mut maker = Maker { grammar: &grammar, text: String::new(), blocks: 0 };
        maker.follow(&grammar.rules["module"], goal);
        maker.text
    };
    let mut made: Vec<String> = goals.iter().map(|goal| write(Some(*goal))).collect();
    made.sort();
    made.dedup();
    made
}
