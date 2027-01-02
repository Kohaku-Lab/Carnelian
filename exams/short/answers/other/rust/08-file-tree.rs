use std::collections::BTreeMap;
use std::io;

type Children = BTreeMap<String, Node>;

enum Node {
    Directory(Children),
    File(i64),
}

fn valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains('/') && !name.contains(char::is_whitespace)
}

fn validate_path(path: &str) -> Result<(), String> {
    if path == "/" || path.strip_prefix('/').is_some_and(|p| p.split('/').all(valid_name)) {
        Ok(())
    } else {
        Err(format!("invalid path {path}"))
    }
}

fn split_path(path: &str) -> (&str, &str) {
    let (parent, name) = path.rsplit_once('/').unwrap();
    (if parent.is_empty() { "/" } else { parent }, name)
}

fn join(parent: &str, name: &str) -> String {
    format!("{}/{name}", parent.trim_end_matches('/'))
}

impl Node {
    fn directory() -> Self {
        Self::Directory(Children::new())
    }

    fn lookup(&mut self, path: &str) -> Result<&mut Self, String> {
        let mut node = self;
        for part in path.split('/').skip(1).filter(|s| !s.is_empty()) {
            let Self::Directory(children) = node else {
                return Err(format!("not found {path}"));
            };
            node = children.get_mut(part).ok_or_else(|| format!("not found {path}"))?;
        }
        Ok(node)
    }

    fn children(&mut self, path: &str) -> Result<&mut Children, String> {
        match self.lookup(path)? {
            Self::Directory(children) => Ok(children),
            Self::File(_) => Err(format!("not a directory {path}")),
        }
    }

    fn create(&mut self, path: &str, new_node: Self) -> Result<(), String> {
        let (parent, name) = split_path(path);
        let mut children = self.children("/")?;
        let mut prefix = String::new();
        for part in parent.split('/').skip(1).filter(|s| !s.is_empty()) {
            prefix.push('/');
            prefix.push_str(part);
            match children.get_mut(part) {
                Some(Self::Directory(next)) => children = next,
                Some(Self::File(_)) => return Err(format!("not a directory {prefix}")),
                None => return Err(format!("not found {prefix}")),
            }
        }
        if children.contains_key(name) {
            return Err(format!("already exists {path}"));
        }
        children.insert(name.to_owned(), new_node);
        Ok(())
    }

    fn detach(&mut self, path: &str) -> Self {
        let (parent, name) = split_path(path);
        self.children(parent).unwrap().remove(name).unwrap()
    }

    fn relocate(&mut self, src: &str, dst: &str, name: &str) -> Result<(), String> {
        self.lookup(src)?;
        let children = self.children(dst)?;
        if dst == src || dst.strip_prefix(src).is_some_and(|s| s.starts_with('/')) {
            return Err("cannot move into self".into());
        }
        if children.contains_key(name) {
            return Err(format!("already exists {}", join(dst, name)));
        }
        let node = self.detach(src);
        self.children(dst).unwrap().insert(name.to_owned(), node);
        Ok(())
    }

    fn render(&self, name: &str, depth: usize, lines: &mut Vec<String>) -> i128 {
        let index = lines.len();
        lines.push(String::new());
        let (suffix, size) = match self {
            Self::File(size) => ("", i128::from(*size)),
            Self::Directory(children) => {
                let total = children.iter().map(|(child, node)| node.render(child, depth + 1, lines)).sum();
                ("/", total)
            }
        };
        lines[index] = format!("{}{name}{suffix} ({size})", "  ".repeat(depth));
        size
    }

    fn find(&self, path: &str, needle: &str) -> bool {
        let mut found = path != "/" && split_path(path).1.contains(needle);
        if found {
            println!("{path}");
        }
        if let Self::Directory(children) = self {
            for (name, child) in children {
                found |= child.find(&join(path, name), needle);
            }
        }
        found
    }

    fn execute(&mut self, tokens: &[&str]) -> Result<(), String> {
        let cmd = tokens[0];
        let expected = match cmd {
            "MKDIR" | "RM" | "TREE" => 2,
            "CREATE" | "RESIZE" | "MV" | "RENAME" | "FIND" => 3,
            _ => return Err(format!("unknown command {cmd}")),
        };
        if tokens.len() != expected {
            return Err("invalid arguments".into());
        }
        let path = tokens[1];
        validate_path(path)?;
        if cmd == "MV" {
            validate_path(tokens[2])?;
        }
        if cmd == "RENAME" && !valid_name(tokens[2]) {
            return Err(format!("invalid name {}", tokens[2]));
        }
        let size = if matches!(cmd, "CREATE" | "RESIZE") {
            tokens[2].parse::<i64>().ok().filter(|&n| n >= 0).ok_or("invalid size")?
        } else {
            0
        };
        if path == "/" && matches!(cmd, "MKDIR" | "CREATE" | "RM" | "MV" | "RENAME") {
            return Err("cannot modify root".into());
        }
        let (parent, name) = split_path(path);
        match cmd {
            "MKDIR" => self.create(path, Self::directory())?,
            "CREATE" => self.create(path, Self::File(size))?,
            "RESIZE" => match self.lookup(path)? {
                Self::File(old) => *old = size,
                Self::Directory(_) => return Err(format!("not a file {path}")),
            },
            "RM" => {
                self.lookup(path)?;
                self.detach(path);
            }
            "MV" => self.relocate(path, tokens[2], name)?,
            "RENAME" => self.relocate(path, parent, tokens[2])?,
            "TREE" => {
                let mut lines = Vec::new();
                self.lookup(path)?.render(name, 0, &mut lines);
                for line in lines {
                    println!("{line}");
                }
            }
            "FIND" => {
                if !self.lookup(path)?.find(path, tokens[2]) {
                    println!("FIND NONE");
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut root = Node::directory();
    for (i, line) in input.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let tokens: Vec<_> = line.split_ascii_whitespace().collect();
        if let Err(e) = root.execute(&tokens) {
            println!("ERROR line {}: {e}", i + 1);
        }
    }
    Ok(())
}
