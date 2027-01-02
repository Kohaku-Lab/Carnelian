use std::collections::HashMap;
use std::io;

struct Error {
    col: usize,
    message: String,
}

impl Error {
    fn at(col: usize, message: impl Into<String>) -> Self {
        Self { col, message: message.into() }
    }
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    col: usize,
}

fn ident_len(s: &str) -> usize {
    if !s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return 0;
    }
    s.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count()
}

fn tokenize(line: &str, mut pos: usize) -> Result<Vec<Token<'_>>> {
    let mut tokens = Vec::new();
    while pos < line.len() {
        let rest = &line[pos..];
        let len = match rest.chars().next().unwrap() {
            ' ' | '\t' => {
                pos += 1;
                continue;
            }
            '0'..='9' => rest.bytes().take_while(u8::is_ascii_digit).count(),
            'a'..='z' | 'A'..='Z' | '_' => ident_len(rest),
            '+' | '-' | '*' | '/' | '%' | '(' | ')' => 1,
            c => return Err(Error::at(pos + 1, format!("unexpected character '{c}'"))),
        };
        tokens.push(Token { text: &rest[..len], col: pos + 1 });
        pos += len;
    }
    tokens.push(Token { text: "", col: pos + 1 });
    Ok(tokens)
}

enum Op<'a> {
    Number(i64),
    Load(Token<'a>),
    Negate,
    Binary(Token<'a>),
}

struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    pos: usize,
    code: Vec<Op<'a>>,
}

impl<'a> Parser<'a> {
    fn current(&self) -> Token<'a> {
        self.tokens[self.pos]
    }

    fn expr(&mut self) -> Result<()> {
        self.term()?;
        while matches!(self.current().text, "+" | "-") {
            let op = self.current();
            self.pos += 1;
            self.term()?;
            self.code.push(Op::Binary(op));
        }
        Ok(())
    }

    fn term(&mut self) -> Result<()> {
        self.unary()?;
        while matches!(self.current().text, "*" | "/" | "%") {
            let op = self.current();
            self.pos += 1;
            self.unary()?;
            self.code.push(Op::Binary(op));
        }
        Ok(())
    }

    fn unary(&mut self) -> Result<()> {
        let mut negative = false;
        while matches!(self.current().text, "+" | "-") {
            negative ^= self.current().text == "-";
            self.pos += 1;
        }
        let token = self.current();
        self.pos += 1;
        match token.text {
            "(" => {
                self.expr()?;
                if self.current().text != ")" {
                    return Err(Error::at(self.current().col, "expected ')'"));
                }
                self.pos += 1;
            }
            text if text.starts_with(|c: char| c.is_ascii_digit()) => {
                let n = text.parse::<u64>().map_err(|_| Error::at(token.col, "expected expression"))?;
                self.code.push(Op::Number(n as i64));
            }
            text if ident_len(text) > 0 => self.code.push(Op::Load(token)),
            _ => return Err(Error::at(token.col, "expected expression")),
        }
        if negative {
            self.code.push(Op::Negate);
        }
        Ok(())
    }

    fn parse(mut self) -> Result<Vec<Op<'a>>> {
        self.expr()?;
        let token = self.current();
        if !token.text.is_empty() {
            return Err(Error::at(token.col, format!("unexpected token '{}'", token.text)));
        }
        Ok(self.code)
    }
}

fn evaluate(code: Vec<Op<'_>>, vars: &HashMap<&str, i64>) -> Result<i64> {
    let mut stack = Vec::<i64>::new();
    for op in code {
        let value = match op {
            Op::Number(n) => n,
            Op::Load(Token { text, col }) => *vars.get(text)
                .ok_or_else(|| Error::at(col, format!("undefined variable '{text}'")))?,
            Op::Negate => stack.pop().unwrap().wrapping_neg(),
            Op::Binary(Token { text, col }) => {
                let b = stack.pop().unwrap();
                let a = stack.pop().unwrap();
                match text {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" | "%" if b == 0 => return Err(Error::at(col, "division by zero")),
                    "/" => a / b,
                    "%" => a.wrapping_rem(b),
                    _ => unreachable!(),
                }
            }
        };
        stack.push(value);
    }
    Ok(stack[0])
}

fn statement<'a>(line: &'a str, vars: &mut HashMap<&'a str, i64>) -> Result<()> {
    let start = line.trim_start_matches([' ', '\t']);
    if start.is_empty() || start.starts_with('#') {
        return Ok(());
    }
    let word = start.split([' ', '\t']).next().unwrap();
    let mut rest = &start[word.len()..];
    let target = match word {
        "EVAL" => None,
        "SET" => {
            rest = rest.trim_start_matches([' ', '\t']);
            let len = ident_len(rest);
            if len == 0 {
                return Err(Error::at(line.len() - rest.len() + 1, "expected identifier"));
            }
            let name = &rest[..len];
            rest = rest[len..].trim_start_matches([' ', '\t']);
            rest = rest.strip_prefix('=').ok_or_else(|| {
                Error::at(line.len() - rest.len() + 1, "expected '='")
            })?;
            Some(name)
        }
        _ => return Err(Error::at(line.len() - start.len() + 1, "unknown statement")),
    };
    let tokens = tokenize(line, line.len() - rest.len())?;
    let parser = Parser { tokens, pos: 0, code: Vec::new() };
    let value = evaluate(parser.parse()?, vars)?;
    if let Some(name) = target {
        vars.insert(name, value);
        println!("{name} = {value}");
    } else {
        println!("{value}");
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut vars = HashMap::new();
    for (i, line) in input.lines().enumerate() {
        if let Err(e) = statement(line, &mut vars) {
            println!("ERROR line {} col {}: {}", i + 1, e.col, e.message);
        }
    }
    Ok(())
}
