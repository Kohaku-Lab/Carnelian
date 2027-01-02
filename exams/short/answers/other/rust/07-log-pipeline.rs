use std::collections::HashMap;
use std::io;
use std::rc::Rc;

type Pipeline<'a> = Vec<Stage<'a>>;

enum Stage<'a> {
    Trim,
    Lower,
    Keep(&'a str),
    Drop(&'a str),
    Prefix(&'a str),
    Replace(&'a str, &'a str),
    Dedup,
    Number(i128),
    Composite(Rc<Pipeline<'a>>),
}

impl<'a> Stage<'a> {
    fn parse(spec: &'a str) -> Result<Self, String> {
        let (kind, rest) = spec.split_once(' ').unwrap_or((spec.trim_end_matches([' ', '\t']), ""));
        let trimmed = rest.trim_matches([' ', '\t']);
        let invalid = || format!("invalid arguments for {kind}");
        match kind {
            "" => Err("invalid stage".into()),
            "trim" if trimmed.is_empty() => Ok(Self::Trim),
            "lower" if trimmed.is_empty() => Ok(Self::Lower),
            "dedup" if trimmed.is_empty() => Ok(Self::Dedup),
            "keep" if !rest.is_empty() => Ok(Self::Keep(rest)),
            "drop" if !rest.is_empty() => Ok(Self::Drop(rest)),
            "prefix" if !rest.is_empty() => Ok(Self::Prefix(rest)),
            "replace" => {
                let (old, new) = rest.split_once(" => ").filter(|(old, _)| !old.is_empty())
                    .ok_or_else(invalid)?;
                Ok(Self::Replace(old, new))
            }
            "number" => trimmed.parse().map(Self::Number).map_err(|_| invalid()),
            "trim" | "lower" | "dedup" | "keep" | "drop" | "prefix" => Err(invalid()),
            _ => Err(format!("unknown stage {kind}")),
        }
    }

    fn apply(&self, lines: &mut Vec<String>) {
        match self {
            Self::Trim => {
                for line in lines {
                    *line = line.trim_matches([' ', '\t']).to_owned();
                }
            }
            Self::Lower => {
                for line in lines {
                    line.make_ascii_lowercase();
                }
            }
            Self::Keep(needle) => lines.retain(|s| s.contains(*needle)),
            Self::Drop(needle) => lines.retain(|s| !s.contains(*needle)),
            Self::Prefix(text) => {
                for line in lines {
                    line.insert_str(0, text);
                }
            }
            Self::Replace(old, new) => {
                for line in lines {
                    *line = line.replace(*old, new);
                }
            }
            Self::Dedup => lines.dedup(),
            Self::Number(start) => {
                for (i, line) in lines.iter_mut().enumerate() {
                    line.insert_str(0, &format!("{}: ", *start + i as i128));
                }
            }
            Self::Composite(stages) => {
                for stage in stages.iter() {
                    stage.apply(lines);
                }
            }
        }
    }
}

#[derive(Default)]
struct Config<'a> {
    main: Pipeline<'a>,
    named: HashMap<&'a str, Rc<Pipeline<'a>>>,
    active: Option<(&'a str, Pipeline<'a>)>,
}

impl<'a> Config<'a> {
    fn directive(&mut self, line: &'a str) -> Result<(), String> {
        let mut words = line.split_whitespace();
        let Some(word) = words.next() else { return Ok(()) };
        if word.starts_with('#') {
            return Ok(());
        }
        let stage = match word {
            "DEFINE" => {
                if self.active.is_some() {
                    return Err("nested DEFINE not allowed".into());
                }
                let name = words.next().filter(|_| words.next().is_none()).ok_or("invalid DEFINE")?;
                if self.named.contains_key(name) {
                    return Err(format!("duplicate pipeline {name}"));
                }
                self.active = Some((name, Vec::new()));
                return Ok(());
            }
            "END" => {
                if words.next().is_some() {
                    return Err("unexpected END".into());
                }
                let (name, pipeline) = self.active.take().ok_or("unexpected END")?;
                self.named.insert(name, Rc::new(pipeline));
                return Ok(());
            }
            "USE" => {
                let name = words.next().filter(|_| words.next().is_none()).ok_or("invalid USE")?;
                let pipeline = self.named.get(name).ok_or_else(|| format!("unknown pipeline {name}"))?;
                Stage::Composite(Rc::clone(pipeline))
            }
            "STAGE" => Stage::parse(line[word.len()..].trim_start_matches([' ', '\t']))?,
            _ => return Err(format!("unknown directive {word}")),
        };
        if let Some((_, stages)) = &mut self.active {
            stages.push(stage);
        } else {
            self.main.push(stage);
        }
        Ok(())
    }
}

fn process(input: &str) -> Result<(), String> {
    let lines: Vec<_> = input.lines().collect();
    let sep = lines.iter().position(|&s| s == "---").ok_or("ERROR: missing separator ---")?;
    let mut config = Config::default();
    for (i, line) in lines[..sep].iter().enumerate() {
        config.directive(line.trim_start()).map_err(|e| format!("ERROR line {}: {e}", i + 1))?;
    }
    if let Some((name, _)) = config.active {
        return Err(format!("ERROR: unclosed DEFINE {name}"));
    }
    let mut data: Vec<String> = lines[sep + 1..].iter().map(|&s| s.to_owned()).collect();
    for stage in &config.main {
        stage.apply(&mut data);
    }
    if data.is_empty() {
        println!("(empty)");
    } else {
        for line in data {
            println!("{line}");
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    if let Err(error) = process(&input) {
        println!("{error}");
    }
    Ok(())
}
