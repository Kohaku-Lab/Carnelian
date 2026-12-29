// Made by Carnelian from main.crn. Change that file, not this one.

//! What Rust brings along: files, writers, time and maps.

/// How often each word is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tally {
    pub counts: std::collections::HashMap<String, i64>,
}

impl Tally {
    pub fn new(counts: std::collections::HashMap<String, i64>) -> Self {
        Self { counts }
    }

    pub fn add(&mut self, word: &str) {
        let _ = self.counts.insert(word.to_owned(), (crn::int({
            let value = self.counts.get(word).copied();
            if value.is_some_and(|one| one != 0) { value.unwrap() } else { 0 }
        }) + 1).at(52));
    }
}

pub fn write_lines(path: &std::path::PathBuf, lines: &[String]) -> Result<(), std::io::Error> {
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    for line in lines {
        add(&mut out, line)?;
    }
    std::io::Write::flush(&mut out)?;
    Ok(())
}

pub fn add<W: std::io::Write>(out: &mut W, line: &str) -> Result<(), std::io::Error> {
    std::io::Write::write_all(out, line.as_bytes())?;
    std::io::Write::write_all(out, b"\n")?;
    Ok(())
}

pub fn long_lines(path: &str, least: i64) -> Result<Vec<String>, std::io::Error> {
    let mut out = Vec::new();
    for line in &lines_of(path)? {
        if (line.chars().count() as i64) >= least {
            out.push(line.clone());
        }
    }
    Ok(out)
}

pub fn lines_of(path: &str) -> Result<Vec<String>, std::io::Error> {
    let mut found = Vec::<String>::new();
    for (number, line) in (1_i64..).zip(std::io::BufRead::lines(std::io::BufReader::new(std::fs::File::open(path)?))) {
        let line = line?;
        found.push(format!("{number}: {line}"));
    }
    Ok(found)
}

#[allow(unused_assignments)]
pub fn count(path: &str) -> i64 {
    let mut total = 0;
    let failed = 'tried1: {
        for line in std::io::BufRead::lines(std::io::BufReader::new(match std::fs::File::open(path) {
            Ok(value) => value,
            Err(error) => break 'tried1 Some(error),
        })) {
            let line = match line {
                Ok(value) => value,
                Err(error) => break 'tried1 Some(error),
            };
            total = (crn::int(total) + line.chars().count() as i64).at(40);
        }
        None
    };
    if failed.is_some() {
        return -1;
    }
    total
}

pub fn tallied(words: &[String]) -> String {
    let mut tally = Tally::new(std::collections::HashMap::<String, i64>::new());
    for word in words {
        tally.add(word);
    }
    let mut more = tally.counts.clone();
    let _ = more.insert("more".to_owned(), 1);
    let _ = tally.counts.remove("b");
    format!("{} {} {} {}", crn::repr(&tally.counts.get("a").copied()), crn::repr(&tally.counts.get("b").copied()), crn::count(tally.counts.len(), 65), crn::count(more.len(), 65))
}

pub fn before_and_after() -> String {
    let mut names = std::collections::HashMap::<i64, String>::new();
    let _ = names.insert(1, "Ann".to_owned());
    let first = names.get(&1).cloned();
    let _ = names.insert(1, "Bo".to_owned());
    format!("{} {} {}", first.as_deref().unwrap_or("None"), names.get(&1).map(String::as_str).unwrap_or("None"), names.get(&2).map(String::as_str).unwrap_or("None"))
}

pub fn whole(path: &std::path::PathBuf) -> Result<String, std::io::Error> {
    let file = std::fs::File::open(path)?;
    let mut text = b"".to_vec();
    for byte in std::io::Read::bytes(file) {
        let byte = byte? as i64;
        text = {
            let mut joined = text.to_vec();
            joined.extend(crn::to_bytes(&vec![byte], 81));
            joined
        };
    }
    Ok(crn::stop(crn::decode(&text), 82))
}

pub fn files(folder: &str) -> Result<i64, std::io::Error> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        names.push(entry.path());
    }
    for path in &names {
        std::fs::remove_file(path)?;
    }
    Ok(names.len() as i64)
}

pub fn waited(wait: &std::time::Duration) -> bool {
    let begin = std::time::Instant::now();
    &begin.elapsed() < wait && wait == &std::time::Duration::from_millis(1500) && crn::count(wait.as_secs(), 94) == 1
}

pub fn inside(folder: &str, name: &str) -> String {
    let path = std::path::PathBuf::from(folder).join(name);
    let last = path.file_name();
    let known = if let Some(last) = last.as_ref() { last.to_str().map(str::to_owned) } else { None };
    format!("{} {} {} {}", known.as_deref().unwrap_or("None"), crn::bool_text(path.exists()), crn::bool_text(path.is_dir()), crn::bool_text(path.to_string_lossy().into_owned().ends_with(name)))
}

pub fn appended(path: &str, line: &str) -> Result<(), std::io::Error> {
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    let mut file = options.open(path)?;
    std::io::Write::write_all(&mut file, line.as_bytes())?;
    Ok(())
}

pub fn says_its_version(tool: &str, words: &[String]) -> Result<bool, std::io::Error> {
    let mut asked = std::process::Command::new(tool);
    asked.env("LANG", "C").arg("--version");
    for word in words {
        asked.arg(word);
    }
    let said = asked.output()?;
    let short = std::process::Command::new(tool).arg("-V").env("LANG", "C").output()?;
    let same = said.stdout.as_slice() == short.stdout.as_slice() && (said.stderr.as_slice().len() as i64) == 0;
    Ok(said.status.success() && same)
}

mod crn {
    /// A bool as it is written in a program.
    pub fn bool_text(value: bool) -> &'static str {
        if value { "True" } else { "False" }
    }

    /// The count as an int, or a stop that names the line when it does not fit into one.
    pub fn count<T: TryInto<i64> + Copy + std::fmt::Display>(count: T, line: u32) -> i64 {
        match count.try_into() {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {count} does not fit into int"),
        }
    }

    /// The text that these bytes are in UTF-8.
    pub fn decode(bytes: &[u8]) -> Result<String, ParseError> {
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(text.to_owned()),
            Err(why) => Err(ParseError { message: format!("these bytes are no text: {why}") }),
        }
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

    /// A text could not be read as what it should be.
    #[derive(Debug)]
    pub struct ParseError {
        pub message: String,
    }

    impl std::fmt::Display for ParseError {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str(&self.message)
        }
    }

    impl std::error::Error for ParseError {}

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

    /// The value, or a stop that names the line, the error and what caused it.
    pub fn stop<T, E: std::error::Error>(result: Result<T, E>, line: u32) -> T {
        let error = match result {
            Ok(value) => return value,
            Err(error) => error,
        };

        let mut said = error.to_string();
        let mut cause = error.source();
        while let Some(one) = cause {
            said += &format!(": {one}");
            cause = one.source();
        }
        panic!("main.crn:{line}: {said}")
    }

    /// A byte for each int, or a stop that names the line when one does not fit.
    pub fn to_bytes(numbers: &[i64], line: u32) -> Vec<u8> {
        let byte = |number: &i64| match u8::try_from(*number) {
            Ok(byte) => byte,
            Err(_) => panic!("main.crn:{line}: {number} is no byte"),
        };
        numbers.iter().map(byte).collect()
    }
}
