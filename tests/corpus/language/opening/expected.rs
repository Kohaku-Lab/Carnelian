// Made by Carnelian from main.crn. Change that file, not this one.

//! Files that a `with` opens and closes, and what comes from Rust in one.

#[derive(Debug)]
pub struct Bad {
    pub path: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl Bad {
    pub fn new(path: String) -> Self {
        Self { path, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for Bad {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Bad(path={:?})", self.path)
    }
}

impl std::error::Error for Bad {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

pub fn save(path: &str, words: &[String]) -> Result<(), std::io::Error> {
    let mut held = crn::open_to(path, false)?;
    let left: Option<Result<(), std::io::Error>> = 'left1: {
        for word in words {
            let _ = match crn::write(&mut held, &format!("{word}\n")) {
                Ok(()) => {},
                Err(error) => break 'left1 Some(Err(error)),
            };
        }
        None
    };
    crn::close(held)?;
    if let Some(given) = left {
        return given;
    }
    Ok(())
}

pub fn more(path: &str, word: &str) -> Result<(), Bad> {
    let mut held = crn::open_to(path, true).map_err(|cause| Bad::new(path.to_owned()).because(cause))?;
    let left: Option<Result<(), Bad>> = 'left1: {
        let _ = match crn::write(&mut held, word) {
            Ok(()) => {},
            Err(cause) => break 'left1 Some(Err(Bad::new(path.to_owned()).because(cause))),
        };
        None
    };
    crn::close(held).map_err(|cause| Bad::new(path.to_owned()).because(cause))?;
    if let Some(given) = left {
        return given;
    }
    Ok(())
}

#[allow(unused_assignments)]
pub fn total(path: &str) -> Result<i64, std::io::Error> {
    let mut count = 0;
    let mut held = crn::open(path)?;
    let left: Option<Result<i64, std::io::Error>> = 'left1: {
        for line in crn::lines(&mut held) {
            let line = match line {
                Ok(value) => value,
                Err(error) => break 'left1 Some(Err(error)),
            };
            count = (crn::int(count) + line.chars().count() as i64).at(27);
        }
        None
    };
    std::mem::drop(held);
    if let Some(given) = left {
        return given;
    }
    Ok(count)
}

pub fn first_long(path: &str, least: i64) -> Result<String, std::io::Error> {
    let mut held = crn::open(path)?;
    let left: Option<Result<String, std::io::Error>> = 'left1: {
        for line in crn::lines(&mut held) {
            let line = match line {
                Ok(value) => value,
                Err(error) => break 'left1 Some(Err(error)),
            };
            if (line.chars().count() as i64) > least {
                break 'left1 Some(Ok(crn::strip(&line).to_owned()));
            }
        }
        None
    };
    std::mem::drop(held);
    if let Some(given) = left {
        return given;
    }
    Ok("none".to_owned())
}

pub fn copied(source: &str, target: &str) -> Result<(), std::io::Error> {
    let mut held = crn::open(source)?;
    let left_: Option<Result<(), std::io::Error>> = 'left1: {
        let mut held2 = match crn::open_to(target, false) {
            Ok(value) => value,
            Err(error) => break 'left1 Some(Err(error)),
        };
        let left: Option<Result<(), std::io::Error>> = 'left2: {
            let _ = match crn::write(&mut held2, &(match crn::read(&mut held) {
                Ok(value) => value,
                Err(error) => break 'left2 Some(Err(error)),
            })) {
                Ok(()) => {},
                Err(error) => break 'left2 Some(Err(error)),
            };
            None
        };
        let _ = match crn::close(held2) {
            Ok(()) => {},
            Err(error) => break 'left1 Some(Err(error)),
        };
        if let Some(given) = left {
            break 'left1 Some(given);
        }
        None
    };
    std::mem::drop(held);
    if let Some(given) = left_ {
        return given;
    }
    Ok(())
}

pub fn head(file: &mut std::io::BufReader<std::fs::File>, count: i64) -> Result<Vec<String>, std::io::Error> {
    let mut found = Vec::<String>::new();
    for line in crn::lines(file) {
        let line = line?;
        found.push(line);
        if (found.len() as i64) == count {
            break;
        }
    }
    Ok(found)
}

pub fn two_parts(path: &str) -> Result<String, std::io::Error> {
    let mut held = crn::open(path)?;
    let left: Result<String, std::io::Error> = 'left1: {
        let first = match head(&mut held, 1) {
            Ok(value) => value,
            Err(error) => break 'left1 Err(error),
        };
        let rest = match crn::read(&mut held) {
            Ok(value) => value,
            Err(error) => break 'left1 Err(error),
        };
        break 'left1 Ok(format!("{} {}", crn::repr(&first), crn::repr(&({
            let mut out = Vec::new();
            for &line in &crn::words(&rest) {
                out.push(line.to_owned());
            }
            out
        }))));
    };
    std::mem::drop(held);
    left
}

pub fn tried(path: &str) -> String {
    let _ = 'tried1: {
        let mut held = match crn::open(path) {
            Ok(value) => value,
            Err(error) => break 'tried1 error,
        };
        let left: String = 'left2: {
            break 'left2 match crn::read(&mut held) {
                Ok(value) => value,
                Err(error) => {
                let raised = error;
                break 'tried1 raised
            },
            };
        };
        std::mem::drop(held);
        return left;
    };
    "not there".to_owned()
}

pub fn by_rust(path: &std::path::PathBuf) -> Result<(), std::io::Error> {
    let mut held = std::fs::File::create(path)?;
    let left: Option<Result<(), std::io::Error>> = 'left1: {
        let _ = match std::io::Write::write_all(&mut held, b"raw") {
            Ok(()) => {},
            Err(error) => break 'left1 Some(Err(error)),
        };
        None
    };
    crn::close(held)?;
    if let Some(given) = left {
        return given;
    }
    let mut held2 = crn::open(path)?;
    let left_: Option<Result<(), std::io::Error>> = 'left2: {
        println!("{}", match crn::read(&mut held2) {
            Ok(value) => value,
            Err(error) => break 'left2 Some(Err(error)),
        });
        None
    };
    std::mem::drop(held2);
    if let Some(given) = left_ {
        return given;
    }
    Ok(())
}

pub fn filled(path: &std::path::PathBuf, words: &[String]) -> Result<(), std::io::Error> {
    let mut held = std::io::BufWriter::new(std::fs::File::create(path)?);
    let left: Option<Result<(), std::io::Error>> = 'left1: {
        for word in words {
            let _ = match std::io::Write::write_all(&mut held, word.as_bytes()) {
                Ok(()) => {},
                Err(error) => break 'left1 Some(Err(error)),
            };
        }
        None
    };
    crn::close(held)?;
    if let Some(given) = left {
        return given;
    }
    Ok(())
}

#[allow(unused_assignments)]
pub fn twice(path: &str) -> Result<i64, std::io::Error> {
    let mut count = 0;
    let failed = 'tried1: {
        let mut held = match crn::open(path) {
            Ok(value) => value,
            Err(error) => break 'tried1 Some(error),
        };
        count = (crn::int(count) + (match crn::read(&mut held) {
            Ok(value) => value,
            Err(error) => {
            let raised = error;
            break 'tried1 Some(raised)
        },
        }).chars().count() as i64).at(87);
        std::mem::drop(held);
        let mut held2 = match crn::open(path) {
            Ok(value) => value,
            Err(error) => break 'tried1 Some(error),
        };
        count = (crn::int(count) + ({
            let mut count_ = 0_i64;
            for one in crn::lines(&mut held2) {
                match one {
                    Ok(value) => value,
                    Err(error) => {
                    let raised_ = error;
                    break 'tried1 Some(raised_)
                },
                };
                count_ = count_ + 1;
            }
            count_
        })).at(89);
        std::mem::drop(held2);
        None
    };
    if failed.is_some() {
        return Ok(-1);
    }
    Ok(count)
}

pub fn full(path: &str) -> String {
    let failed = 'tried1: {
        let mut held = match crn::open_to(path, false) {
            Ok(value) => value,
            Err(error) => break 'tried1 Some(error),
        };
        let _ = match crn::write(&mut held, "lost") {
            Ok(()) => {},
            Err(error) => {
            let raised = error;
            let _ = match crn::close(held) {
                Ok(()) => {},
                Err(error) => break 'tried1 Some(error),
            };
            break 'tried1 Some(raised)
        },
        };
        let _ = match crn::close(held) {
            Ok(()) => {},
            Err(error) => break 'tried1 Some(error),
        };
        None
    };
    if failed.is_some() {
        return "not written".to_owned();
    }
    "written".to_owned()
}

pub fn found(path: &str, other: &str, word: &str) -> String {
    'loop1: for again in 0..3_i64 {
        let _ = 'tried1: {
            let mut held = match crn::open(path) {
                Ok(value) => value,
                Err(error_) => break 'tried1 error_,
            };
            let left_: String = 'left2: {
                let mut held2 = match crn::open_to(other, false) {
                    Ok(value) => value,
                    Err(error_) => {
                    let raised = error_;
                    break 'tried1 raised
                },
                };
                let left: String = 'left3: {
                    for line in crn::lines(&mut held) {
                        let line = match line {
                            Ok(value) => value,
                            Err(error_) => {
                            let raised_ = error_;
                            let _ = match crn::close(held2) {
                                Ok(()) => {},
                                Err(error_) => break 'tried1 error_,
                            };
                            break 'tried1 raised_
                        },
                        };
                        if again == 0 {
                            continue;
                        }
                        if crn::strip(&line) == word {
                            break;
                        }
                        let _ = match crn::write(&mut held2, &line) {
                            Ok(()) => {},
                            Err(error_) => {
                            let raised__ = error_;
                            let _ = match crn::close(held2) {
                                Ok(()) => {},
                                Err(error_) => break 'tried1 error_,
                            };
                            break 'tried1 raised__
                        },
                        };
                    }
                    if again == 1 {
                        let _ = match crn::close(held2) {
                            Ok(()) => {},
                            Err(error_) => break 'tried1 error_,
                        };
                        continue 'loop1;
                    }
                    break 'left3 format!("{again} {}", match crn::read(&mut held) {
                        Ok(value) => value,
                        Err(error_) => {
                        let raised___ = error_;
                        let _ = match crn::close(held2) {
                            Ok(()) => {},
                            Err(error_) => break 'tried1 error_,
                        };
                        break 'tried1 raised___
                    },
                    });
                };
                let _ = match crn::close(held2) {
                    Ok(()) => {},
                    Err(error_) => {
                    let raised____ = error_;
                    break 'tried1 raised____
                },
                };
                break 'left2 left;
            };
            std::mem::drop(held);
            return left_;
        };
        break;
    }
    "nowhere".to_owned()
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// Writes what is still waiting, and closes the file.
    pub fn close(mut file: impl std::io::Write) -> std::io::Result<()> {
        file.flush()
    }

    /// The shortest text that is read as the same float again.
    pub fn float_text(number: f64) -> String {
        if !number.is_finite() {
            return number.to_string().to_lowercase();
        }

        // As few digits as are needed. Of two texts that are as near, the last digit is even.
        let mut text = format!("{number:e}");
        let count = text.bytes().filter(u8::is_ascii_digit).count();
        let end = text.find('e').map_or(0, |at| text[at..].bytes().filter(u8::is_ascii_digit).count());
        let even = format!("{number:.*e}", count - end - 1);
        if even.parse() == Ok(number) {
            text = even;
        }

        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let power: i32 = power.parse().unwrap_or(0);

        if !(-4..16).contains(&power) {
            let sign = if power < 0 { '-' } else { '+' };
            return format!("{digits}e{sign}{:02}", power.abs());
        }
        let behind = (count - end) as i32 - 1 - power;
        format!("{number:.*}", behind.max(1) as usize)
    }

    /// A number while it is being calculated, or why there is none.
    pub struct Int(Result<i64, &'static str>);

    /// Begins a calculation.
    pub fn int(number: i64) -> Int {
        Int(Ok(number))
    }

    /// Why a calculation gives nothing.
    const TOO_LARGE: &str = "the result does not fit into int";

    impl Int {
        /// The result, or a stop that names the line.
        pub fn at(self, line: u32) -> i64 {
            match self.0 {
                Ok(number) => number,
                Err(why) => panic!("main.crn:{line}: {why}"),
            }
        }
    }

    macro_rules! steps {
        ($($name:ident $step:ident $with:expr;)*) => {$(
            impl std::ops::$name<Int> for Int {
                type Output = Int;

                fn $step(self, other: Int) -> Int {
                    Int(self.0.and_then(|a| other.0.and_then(|b| $with(a, b))))
                }
            }

            impl std::ops::$name<i64> for Int {
                type Output = Int;

                fn $step(self, other: i64) -> Int {
                    Int(self.0.and_then(|a| $with(a, other)))
                }
            }
        )*};
    }

    steps! {
        Add add |a: i64, b| a.checked_add(b).ok_or(TOO_LARGE);
        Sub sub |a: i64, b| a.checked_sub(b).ok_or(TOO_LARGE);
        Mul mul |a: i64, b| a.checked_mul(b).ok_or("the result does not fit into int; use bigint(a) * b");
    }

    impl std::ops::Neg for Int {
        type Output = Int;

        fn neg(self) -> Int {
            Int(self.0.and_then(|number| number.checked_neg().ok_or(TOO_LARGE)))
        }
    }

    /// Each line that is left, with `\n` for its line end.
    pub fn lines<F: std::io::BufRead>(
        file: &mut F,
    ) -> impl Iterator<Item = std::io::Result<String>> + '_ {
        let mut found = std::collections::VecDeque::new();
        std::iter::from_fn(move || {
            if found.is_empty() {
                let mut line = String::new();

                match file.read_line(&mut line) {
                    Ok(0) => return None,
                    Ok(_) if !line.as_bytes().contains(&b'\r') => return Some(Ok(line)),
                    Ok(_) if trim_crlf(&mut line) => return Some(Ok(line)),
                    Ok(_) => line = line.replace("\r\n", "\n").replace('\r', "\n"),
                    Err(error) => return Some(Err(error)),
                }
                found.extend(line.split_inclusive('\n').map(String::from));
            }

            found.pop_front().map(Ok)
        })
    }

    /// Normalizes a single trailing `\r\n` in place when there is no earlier `\r`.
    fn trim_crlf(line: &mut String) -> bool {
        if !line.ends_with("\r\n") || line.as_bytes()[..line.len() - 2].contains(&b'\r') {
            return false;
        }
        line.truncate(line.len() - 2);
        line.push('\n');
        true
    }

    /// A file, to read it.
    pub fn open(path: impl AsRef<std::path::Path>) -> std::io::Result<std::io::BufReader<std::fs::File>> {
        std::fs::File::open(path).map(std::io::BufReader::new)
    }

    /// A file, to write it. It is empty then, unless it `keeps` what is there.
    pub fn open_to(
        path: impl AsRef<std::path::Path>,
        keeps: bool,
    ) -> std::io::Result<std::io::BufWriter<std::fs::File>> {
        let mut how = std::fs::OpenOptions::new();
        how.create(true).write(true).append(keeps).truncate(!keeps);
        how.open(path).map(std::io::BufWriter::new)
    }

    /// What is left to read, with `\n` for every line end.
    pub fn read(file: &mut impl std::io::Read) -> std::io::Result<String> {
        let text = std::io::read_to_string(file)?;
        Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
    }

    /// A value as it is written in a program.
    pub fn repr<T: Repr + ?Sized>(value: &T) -> String {
        let mut out = String::new();
        value.write(&mut out);
        out
    }

    /// What can be written as in a program.
    pub trait Repr {
        /// Adds the value to a text.
        fn write(&self, out: &mut String);
    }

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
        }
    }

    impl Repr for f64 {
        fn write(&self, out: &mut String) {
            *out += &float_text(*self);
        }
    }

    impl Repr for bool {
        fn write(&self, out: &mut String) {
            *out += bool_text(*self);
        }
    }

    impl Repr for String {
        fn write(&self, out: &mut String) {
            self.as_str().write(out);
        }
    }

    impl Repr for str {
        fn write(&self, out: &mut String) {
            let quote = if self.contains('\'') && !self.contains('"') { '"' } else { '\'' };

            out.push(quote);
            for one in self.chars() {
                match one {
                    '\n' => *out += "\\n",
                    '\r' => *out += "\\r",
                    '\t' => *out += "\\t",
                    '\\' => *out += "\\\\",
                    _ if one == quote => out.extend(['\\', one]),
                    _ if is_printable(one) => out.push(one),

                    '\0'..='\u{ff}' => *out += &format!("\\x{:02x}", one as u32),
                    '\0'..='\u{ffff}' => *out += &format!("\\u{:04x}", one as u32),
                    _ => *out += &format!("\\U{:08x}", one as u32),
                }
            }
            out.push(quote);
        }
    }

    /// Whether a character is written as it is: all but controls, marks of format, private ones and
    /// spaces other than the one between words.
    fn is_printable(one: char) -> bool {
        !matches!(one,
            '\0'..='\u{1f}' | '\u{7f}'..='\u{a0}' | '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}'
            | '\u{6dd}' | '\u{70f}' | '\u{890}'..='\u{891}' | '\u{8e2}' | '\u{1680}' | '\u{180e}'
            | '\u{2000}'..='\u{200f}' | '\u{2028}'..='\u{202f}' | '\u{205f}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}' | '\u{3000}' | '\u{e000}'..='\u{f8ff}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
    }

    impl<T: Repr> Repr for [T] {
        fn write(&self, out: &mut String) {
            out.push('[');
            for (at, one) in self.iter().enumerate() {
                if at > 0 {
                    *out += ", ";
                }
                one.write(out);
            }
            out.push(']');
        }
    }

    impl<T: Repr> Repr for Vec<T> {
        fn write(&self, out: &mut String) {
            self.as_slice().write(out);
        }
    }

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    impl<T: Repr> Repr for Option<T> {
        fn write(&self, out: &mut String) {
            match self {
                Some(one) => one.write(out),
                None => *out += "None",
            }
        }
    }

    impl<T: Repr> Repr for Box<T> {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    /// A text without the space at both ends.
    pub fn strip(text: &str) -> &str {
        text.trim_matches(|one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one))
    }

    /// The pieces of a text between its space.
    pub fn words(text: &str) -> Vec<&str> {
        let is_space = |one: char| match one {
            '\t'..='\r' | '\x1c'..=' ' => true,
            _ => one > '\x7f' && one.is_whitespace(),
        };

        // Most lines have no more words than there is room for here.
        let (mut found, mut from) = (Vec::with_capacity(8), 0);
        for (at, one) in text.char_indices().filter(|(_, one)| is_space(*one)) {
            if from < at {
                found.push(&text[from..at]);
            }
            from = at + one.len_utf8();
        }
        if from < text.len() {
            found.push(&text[from..]);
        }
        found
    }

    /// Writes all of a text.
    pub fn write(file: &mut impl std::io::Write, text: &str) -> std::io::Result<()> {
        file.write_all(text.as_bytes())
    }
}
