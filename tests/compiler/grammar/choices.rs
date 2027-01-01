//! Where the grammar has a choice, and how far that is from each rule.

use std::collections::HashMap;

use crate::rules::{rules, Form};

/// A token that is written in several ways: its name, and these.
pub type Token = (&'static str, &'static [&'static str]);

/// Those tokens. The first way is the simplest.
pub const TOKENS: [Token; 7] = [
    ("NAME", &["a", "total", "_x1", "名字"]),
    ("INT", &["7", "0x1f", "1_000", "0B_10", "0_0"]),
    ("FLOAT", &["1.5", "0.25", "2e3", ".5", "5.", "01.e1_0"]),
    ("TEXT", &[r#""a""#, r#"'b "c"'"#, r#""\n\\\x41\u1234""#, "\"\"\"a\n\n  b\"\"\"", r#"r"\d""#]),
    ("BYTES", &[r#"b"a\n""#, r#"b'\xff'"#, r#"Br'\n'"#]),
    ("TEMPLATE", &[r#"t"{x}""#, r#"RT"\n{x}""#, r#"t'{{{n}}}'"#, "t\"\"\"a\n{b}\"\"\""]),
    (
        "FORMAT",
        &[r#"f"""#, r#"Rf"\n{a!s}""#, r#"f"a {b} {{c}}""#, r#"f'{a["b"]:.2f}{ {1: 2}[1] }'"#],
    ),
];

/// One way to go on at one place of the grammar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    /// Where the form is in memory, or the text of a token.
    pub place: usize,
    pub way: usize,
}

/// Where a form is in memory.
pub fn place(form: &Form) -> usize {
    std::ptr::from_ref(form) as usize
}

impl Form {
    /// The forms in it.
    fn parts(&self) -> Vec<&Form> {
        match self {
            Form::Row(all) | Form::Either(all) => all.iter().collect(),
            Form::Maybe(one) | Form::Repeat(one) => vec![one],
            Form::Quoted(_) | Form::Named(_) => Vec::new(),
        }
    }

    /// The choices in it: each way of several, something that may be missing, and something that comes twice.
    fn choices(&self) -> Vec<Choice> {
        let count = match self {
            Form::Either(all) => all.len(),
            Form::Maybe(_) | Form::Repeat(_) => 1,
            _ => 0,
        };
        let own = (0..count).map(|way| Choice { place: place(self), way });
        own.chain(self.parts().into_iter().flat_map(Form::choices)).collect()
    }

    /// The names in it.
    fn names(&self) -> Vec<&str> {
        match self {
            Form::Named(name) => vec![name],
            _ => self.parts().into_iter().flat_map(Form::names).collect(),
        }
    }
}

/// The grammar, and how far it is from each rule to what is looked for.
pub struct Grammar {
    pub rules: HashMap<String, Form>,
    /// How many rules stand in each other in the shortest text of each rule.
    depths: HashMap<String, usize>,
}

impl Grammar {
    /// Reads it.
    pub fn new() -> Self {
        let mut grammar = Self { rules: rules(), depths: HashMap::new() };
        loop {
            let deeper =
                |(name, form): (&String, &Form)| Some((name.clone(), grammar.depth(form)?));
            let depths: HashMap<String, usize> = grammar.rules.iter().filter_map(deeper).collect();
            if depths == grammar.depths {
                return grammar;
            }
            grammar.depths = depths;
        }
    }

    /// The depth of the shortest text of a form, as far as it is known.
    fn depth(&self, form: &Form) -> Option<usize> {
        match form {
            Form::Named(name) if self.rules.contains_key(name) => Some(self.depths.get(name)? + 1),
            Form::Quoted(_) | Form::Named(_) | Form::Maybe(_) | Form::Repeat(_) => Some(0),
            Form::Row(all) => {
                let depths: Option<Vec<usize>> = all.iter().map(|one| self.depth(one)).collect();
                depths.map(|depths| depths.into_iter().max().unwrap_or(0))
            }
            Form::Either(all) => all.iter().filter_map(|one| self.depth(one)).min(),
        }
    }

    /// The way of several that leads to the shortest text.
    pub fn shortest(&self, ways: &[Form]) -> usize {
        let depth = |at: &usize| self.depth(&ways[*at]).unwrap_or(usize::MAX);
        (0..ways.len()).min_by_key(depth).unwrap_or(0)
    }

    /// The choices of a rule and of all that it can lead to.
    pub fn choices(&self, from: &str) -> Vec<Choice> {
        let (mut names, mut at) = (vec![from], 0);
        while at < names.len() {
            let inner = self.rules.get(names[at]).map(Form::names).unwrap_or_default();
            for name in inner {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            at += 1;
        }

        let mut all = Vec::new();
        for name in names {
            match self.rules.get(name) {
                Some(form) => all.extend(form.choices()),
                None => all.extend(TOKENS.iter().filter(|token| token.0 == name).flat_map(ways_of)),
            }
        }
        all
    }

    /// How many rules lie between each rule and a choice.
    pub fn ways_to(&self, choice: Choice) -> HashMap<&str, usize> {
        let mut far: HashMap<&str, usize> = HashMap::new();
        loop {
            let before = far.len();
            for (name, form) in &self.rules {
                let steps = self.steps(form, choice, &far);
                if let Some(steps) = steps.filter(|_| !far.contains_key(name.as_str())) {
                    far.insert(name, steps + 1);
                }
            }

            if far.len() == before {
                return far;
            }
        }
    }

    /// How many rules lie between a form and a choice, when `far` knows that for some rules.
    pub fn steps(&self, form: &Form, choice: Choice, far: &HashMap<&str, usize>) -> Option<usize> {
        if place(form) == choice.place {
            return Some(0);
        }
        match form {
            Form::Named(name) => match TOKENS.iter().find(|token| token.0 == name) {
                Some(token) => ways_of(token).contains(&choice).then_some(0),
                None => far.get(name.as_str()).copied(),
            },
            _ => form.parts().into_iter().filter_map(|one| self.steps(one, choice, far)).min(),
        }
    }
}

/// The choices of a token.
pub fn ways_of(token: &Token) -> Vec<Choice> {
    let place = token.1.as_ptr() as usize;
    (0..token.1.len()).map(|way| Choice { place, way }).collect()
}
