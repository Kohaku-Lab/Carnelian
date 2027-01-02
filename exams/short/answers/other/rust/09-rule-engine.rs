use std::collections::{BTreeSet, HashMap};
use std::io;

fn integer(text: &str) -> Result<i64, &'static str> {
    text.parse().map_err(|_| "invalid integer")
}

#[derive(Clone, Copy)]
enum Predicate<'a> {
    Equal(&'a str),
    NotEqual(&'a str),
    Contains(&'a str),
    Prefix(&'a str),
    Greater(i64),
    AtLeast(i64),
    Less(i64),
    AtMost(i64),
}

impl<'a> Predicate<'a> {
    fn parse(op: &str, value: &'a str) -> Result<Self, String> {
        Ok(match op {
            "==" => Self::Equal(value),
            "!=" => Self::NotEqual(value),
            "contains" => Self::Contains(value),
            "prefix" => Self::Prefix(value),
            ">" => Self::Greater(integer(value)?),
            ">=" => Self::AtLeast(integer(value)?),
            "<" => Self::Less(integer(value)?),
            "<=" => Self::AtMost(integer(value)?),
            _ => return Err(format!("invalid operator {op}")),
        })
    }

    fn matches(self, field: &str) -> bool {
        match self {
            Self::Equal(s) => field == s,
            Self::NotEqual(s) => field != s,
            Self::Contains(s) => field.contains(s),
            Self::Prefix(s) => field.starts_with(s),
            Self::Greater(n) => integer(field).is_ok_and(|x| x > n),
            Self::AtLeast(n) => integer(field).is_ok_and(|x| x >= n),
            Self::Less(n) => integer(field).is_ok_and(|x| x < n),
            Self::AtMost(n) => integer(field).is_ok_and(|x| x <= n),
        }
    }
}

#[derive(Clone, Copy)]
enum Action<'a> {
    Alert(&'a str),
    Tag(&'a str),
    Score(i64),
}

struct Rule<'a> {
    name: &'a str,
    priority: i64,
    event_type: &'a str,
    field: &'a str,
    predicate: Predicate<'a>,
    action: Action<'a>,
    enabled: bool,
    hits: usize,
}

impl<'a> Rule<'a> {
    fn parse(words: &[&'a str]) -> Result<Self, String> {
        let priority = integer(words[2])?;
        let predicate = Predicate::parse(words[6], words[7])?;
        let action = match words[9] {
            "ALERT" => Action::Alert(words[10]),
            "TAG" => Action::Tag(words[10]),
            "SCORE" => Action::Score(integer(words[10])?),
            other => return Err(format!("invalid action {other}")),
        };
        Ok(Self {
            name: words[1],
            priority,
            event_type: words[3],
            field: words[5],
            predicate,
            action,
            enabled: true,
            hits: 0,
        })
    }
}

fn event(rules: &mut [Rule<'_>], words: &[&str]) -> Result<(), String> {
    let mut fields = HashMap::new();
    for &token in &words[3..] {
        let (key, value) = token.split_once('=').filter(|(key, _)| !key.is_empty())
            .ok_or_else(|| format!("invalid field {token}"))?;
        fields.insert(key, value);
    }
    let mut selected: Vec<_> = rules.iter_mut()
        .filter(|r| r.enabled && (r.event_type == "*" || r.event_type == words[2]))
        .collect();
    selected.sort_by_key(|r| r.priority);
    let mut tags = BTreeSet::new();
    let mut alerts = Vec::new();
    let mut score = 0_i128;
    for rule in selected {
        if !fields.get(rule.field).is_some_and(|value| rule.predicate.matches(value)) {
            continue;
        }
        rule.hits += 1;
        match rule.action {
            Action::Alert(label) => alerts.push(format!("{}:{label}", rule.name)),
            Action::Tag(tag) => {
                tags.insert(tag);
            }
            Action::Score(delta) => score += i128::from(delta),
        }
    }
    let tags = tags.into_iter().collect::<Vec<_>>().join(",");
    println!("EVENT {} score={score} tags=[{tags}] alerts=[{}]", words[1], alerts.join(","));
    Ok(())
}

fn process<'a>(rules: &mut Vec<Rule<'a>>, words: &[&'a str]) -> Result<(), String> {
    let valid = match words[0] {
        "RULE" => words.len() == 11 && words[4] == "WHEN" && words[8] == "THEN",
        "ENABLE" | "DISABLE" | "REMOVE" => words.len() == 2,
        "EVENT" => words.len() >= 3,
        "STATS" => words.len() == 1,
        cmd => return Err(format!("unknown command {cmd}")),
    };
    if !valid {
        return Err("invalid syntax".into());
    }
    match words[0] {
        "RULE" => {
            if rules.iter().any(|r| r.name == words[1]) {
                return Err(format!("duplicate rule {}", words[1]));
            }
            rules.push(Rule::parse(words)?);
        }
        "ENABLE" | "DISABLE" | "REMOVE" => {
            let index = rules.iter().position(|r| r.name == words[1])
                .ok_or_else(|| format!("unknown rule {}", words[1]))?;
            if words[0] == "REMOVE" {
                rules.remove(index);
            } else {
                rules[index].enabled = words[0] == "ENABLE";
            }
        }
        "EVENT" => event(rules, words)?,
        "STATS" => {
            if rules.is_empty() {
                println!("STATS NONE");
            }
            for r in rules.iter() {
                println!("RULE {} enabled={} hits={}", r.name, r.enabled, r.hits);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut rules = Vec::new();
    for (i, line) in input.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        if let Err(e) = process(&mut rules, &words) {
            println!("ERROR line {}: {e}", i + 1);
        }
    }
    Ok(())
}
