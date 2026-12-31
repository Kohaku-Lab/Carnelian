// Made by Carnelian from main.crn. Change that file, not this one.

//! Files that a `with` opens and closes, and what comes from Rust in one.

#[derive(Clone, Debug)]
pub struct Bad {
    pub path: String,
    cause: Option<std::rc::Rc<dyn std::error::Error>>,
}

impl Bad {
    pub fn new(path: String) -> Self {
        Self { path, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + 'static) -> Self {
        self.cause = Some(std::rc::Rc::new(cause));
        self
    }
}

impl std::fmt::Display for Bad {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Bad(path={})", crn::repr(&self.path))
    }
}

impl std::error::Error for Bad {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

pub fn save(path: &str, words: &[String]) -> Result<(), std::io::Error> {
    let mut held = crn::open_to(path, false)?;
    {
        for word in words.iter().map(String::as_str) {
            let t15: String = word.to_owned() + "\n";
            let result = crn::write(&mut held, &t15);
            let _t16 = match result {
                Ok(value) => value,
                Err(given) => {
                    let _t19 = crn::close(held)?;
                    return Err(given);
                }
            };
        }
        let _t19 = crn::close(held)?;
    }
    Ok(())
}

pub fn more(path: &str, word: &str) -> Result<(), Bad> {
    let mut held = crn::open_to(path, true).map_err(|error| Bad::new(path.to_owned()).because(error))?;
    {
        let result = crn::write(&mut held, word);
        let _t8 = match result {
            Ok(value) => value,
            Err(error9) => {
                let t10: Bad = Bad::new(path.to_owned());
                let given = t10.because(error9);
                let t12 = held;
                let _t13 = crn::close(t12).map_err(|error| Bad::new(path.to_owned()).because(error))?;
                return Err(given);
            }
        };
        let t12 = held;
        let _t13 = crn::close(t12).map_err(|error| Bad::new(path.to_owned()).because(error))?;
    }
    Ok(())
}

pub fn total(path: &str) -> Result<i64, std::io::Error> {
    let mut count: i64 = 0;
    let mut held = crn::open(path)?;
    for t9 in crn::lines(&mut held) {
        let line: &str = &t9?;
        count = (crn::int(count) + (line.chars().count() as i64)).at(27);
    }
    std::mem::drop(held);
    Ok(count)
}

pub fn first_long(path: &str, least: i64) -> Result<String, std::io::Error> {
    let mut held = crn::open(path)?;
    for t8 in crn::lines(&mut held) {
        let line: &str = &t8?;
        if (line.chars().count() as i64) > least {
            return Ok(crn::strip(line).to_owned());
        }
    }
    std::mem::drop(held);
    Ok("none".to_owned())
}

pub fn copied(source: &str, target: &str) -> Result<(), std::io::Error> {
    let mut held = crn::open(source)?;
    {
        let mut held2 = crn::open_to(target, false)?;
        {
            let result = crn::read(&mut held);
            let t10 = match result {
                Ok(value) => value,
                Err(given) => {
                    let result = crn::close(held2);
                    let _t15 = match result {
                        Ok(value) => value,
                        Err(error16) => {
                            let given = error16;
                            std::mem::drop(held);
                            return Err(given);
                        }
                    };
                    std::mem::drop(held);
                    return Err(given);
                }
            };
            let result = crn::write(&mut held2, &t10);
            let _t12 = match result {
                Ok(value) => value,
                Err(given) => {
                    let result = crn::close(held2);
                    let _t15 = match result {
                        Ok(value) => value,
                        Err(error16) => {
                            let given = error16;
                            std::mem::drop(held);
                            return Err(given);
                        }
                    };
                    std::mem::drop(held);
                    return Err(given);
                }
            };
            let result = crn::close(held2);
            let _t15 = match result {
                Ok(value) => value,
                Err(error16) => {
                    let given = error16;
                    std::mem::drop(held);
                    return Err(given);
                }
            };
        }
        std::mem::drop(held)
    };
    Ok(())
}

pub fn head(file: &mut std::io::BufReader<std::fs::File>, count: i64) -> Result<crn::Shared<Vec<String>>, std::io::Error> {
    let mut found: Vec<String> = Vec::new();
    for t6 in crn::lines(&mut *file) {
        let line: &str = &t6?;
        found.push(line.to_owned());
        if (found.len() as i64) == count {
            break;
        }
    }
    Ok(crn::shared(found))
}

pub fn two_parts(path: &str) -> Result<String, std::io::Error> {
    let mut held = crn::open(path)?;
    let first: crn::Shared<Vec<String>> = head(&mut held, 1_i64)?;
    let rest: String = crn::read(&mut held)?;
    let t13: String = crn::repr(&first).to_string();
    let mut t14: Vec<String> = Vec::new();
    for line in crn::words(&rest) {
        t14.push(line.to_owned());
    }
    Ok(format!("{} {}", t13, crn::repr(&t14)))
}

pub fn tried(path: &str) -> String {
    #[allow(dead_code)]
    enum Failed1 {
        IoError(std::io::Error),
    }
    let failed: Failed1 = 'tried1: {
        let result = crn::open(path);
        let t2 = match result {
            Ok(value) => value,
            Err(error3) => {
                break 'tried1 Failed1::IoError(error3);
            }
        };
        let mut held = t2;
        let result = crn::read(&mut held);
        let t5 = match result {
            Ok(value) => value,
            Err(given) => {
                std::mem::drop(held);
                break 'tried1 Failed1::IoError(given);
            }
        };
        return t5;
    };
    match failed {
        Failed1::IoError(_error7) => return "not there".to_owned(),
    }
}

pub fn by_rust(path: &std::path::PathBuf) -> Result<(), std::io::Error> {
    let mut held = std::fs::File::create(path)?;
    {
        let t6: &[u8] = b"raw".as_slice();
        let result = std::io::Write::write_all(&mut held, t6);
        let _t7 = match result {
            Ok(value) => value,
            Err(given) => {
                let _t10 = crn::close(held)?;
                return Err(given);
            }
        };
        let _t10 = crn::close(held)?;
    }
    let mut held2 = crn::open(path)?;
    println!("{}", crn::read(&mut held2)?.as_str());
    std::mem::drop(held2);
    Ok(())
}

pub fn filled(path: &std::path::PathBuf, words: &[String]) -> Result<(), std::io::Error> {
    let mut held = std::io::BufWriter::new(std::fs::File::create(path)?);
    {
        for word in words.iter().map(String::as_str) {
            let t16: Vec<u8> = word.as_bytes().to_vec();
            let result = std::io::Write::write_all(&mut held, &t16);
            let _t17 = match result {
                Ok(value) => value,
                Err(given) => {
                    let _t20 = crn::close(held)?;
                    return Err(given);
                }
            };
        }
        let _t20 = crn::close(held)?;
    }
    Ok(())
}

pub fn twice(path: &str) -> Result<i64, std::io::Error> {
    let mut count: i64 = 0;
    'done1: {
        #[allow(dead_code)]
        enum Failed1 {
            IoError(std::io::Error),
        }
        let failed: Failed1 = 'tried1: {
            let result = crn::open(path);
            let t6 = match result {
                Ok(value) => value,
                Err(error7) => {
                    break 'tried1 Failed1::IoError(error7);
                }
            };
            let mut held = t6;
            {
                let result = crn::read(&mut held);
                let t9 = match result {
                    Ok(value) => value,
                    Err(given) => {
                        std::mem::drop(held);
                        break 'tried1 Failed1::IoError(given);
                    }
                };
                count = (crn::int(count) + (t9.chars().count() as i64)).at(87);
                std::mem::drop(held)
            };
            let result = crn::open(path);
            let t13 = match result {
                Ok(value) => value,
                Err(error14) => {
                    break 'tried1 Failed1::IoError(error14);
                }
            };
            let mut held2 = t13;
            {
                let mut t16: Vec<String> = Vec::new();
                let mut t17 = crn::lines(&mut held2);
                loop {
                    let result = t17.next().transpose();
                    let t18 = match result {
                        Ok(value) => value,
                        Err(given) => {
                            std::mem::drop(held2);
                            break 'tried1 Failed1::IoError(given);
                        }
                    };
                    let Some(t20) = &t18 else {
                        break;
                    };
                    let line: &str = t20;
                    t16.push(line.to_owned());
                }
                count = (crn::int(count) + (t16.len() as i64)).at(89);
                std::mem::drop(held2)
            };
            break 'done1;
        };
        match failed {
            Failed1::IoError(_error23) => return Ok(-1_i64),
        }
    }
    Ok(count)
}

pub fn full(path: &str) -> String {
    'done1: {
        #[allow(dead_code)]
        enum Failed1 {
            IoError(std::io::Error),
        }
        let failed: Failed1 = 'tried1: {
            let result = crn::open_to(path, false);
            let t2 = match result {
                Ok(value) => value,
                Err(error3) => {
                    break 'tried1 Failed1::IoError(error3);
                }
            };
            let mut held = t2;
            {
                let result = crn::write(&mut held, "lost");
                let _t6 = match result {
                    Ok(value) => value,
                    Err(given) => {
                        let result = crn::close(held);
                        let _t9 = match result {
                            Ok(value) => value,
                            Err(error10) => {
                                break 'tried1 Failed1::IoError(error10);
                            }
                        };
                        break 'tried1 Failed1::IoError(given);
                    }
                };
                let result = crn::close(held);
                let _t9 = match result {
                    Ok(value) => value,
                    Err(error10) => {
                        break 'tried1 Failed1::IoError(error10);
                    }
                };
            }
            break 'done1;
        };
        match failed {
            Failed1::IoError(_error11) => return "not written".to_owned(),
        }
    }
    "written".to_owned()
}

pub fn found(path: &str, other: &str, word: &str) -> String {
    'way1: for again in 0_i64..3_i64 {
        enum Failed1 {
            IoError(std::io::Error),
        }
        let failed: Failed1 = 'tried1: {
            let result = crn::open(path);
            let t13 = match result {
                Ok(value) => value,
                Err(error14) => {
                    break 'tried1 Failed1::IoError(error14);
                }
            };
            let mut held = t13;
            let result = crn::open_to(other, false);
            let t16 = match result {
                Ok(value) => value,
                Err(given) => {
                    std::mem::drop(held);
                    break 'tried1 Failed1::IoError(given);
                }
            };
            let mut held2 = t16;
            let mut t19 = crn::lines(&mut held);
            loop {
                let result = t19.next().transpose();
                let t20 = match result {
                    Ok(value) => value,
                    Err(given) => {
                        let result = crn::close(held2);
                        let _t36 = match result {
                            Ok(value) => value,
                            Err(error37) => {
                                let given = error37;
                                std::mem::drop(held);
                                break 'tried1 Failed1::IoError(given);
                            }
                        };
                        std::mem::drop(held);
                        break 'tried1 Failed1::IoError(given);
                    }
                };
                let Some(t22) = &t20 else {
                    break;
                };
                let line: &str = t22;
                if again == 0 {
                    continue;
                }
                if crn::strip(line) == word {
                    break;
                }
                let result = crn::write(&mut held2, line);
                let _t27 = match result {
                    Ok(value) => value,
                    Err(given) => {
                        let result = crn::close(held2);
                        let _t36 = match result {
                            Ok(value) => value,
                            Err(error37) => {
                                let given = error37;
                                std::mem::drop(held);
                                break 'tried1 Failed1::IoError(given);
                            }
                        };
                        std::mem::drop(held);
                        break 'tried1 Failed1::IoError(given);
                    }
                };
            }
            if again == 1 {
                let result = crn::close(held2);
                let _t36 = match result {
                    Ok(value) => value,
                    Err(error37) => {
                        let given = error37;
                        std::mem::drop(held);
                        break 'tried1 Failed1::IoError(given);
                    }
                };
                std::mem::drop(held);
                continue 'way1;
            }
            let t31: String = again.to_string();
            let result = crn::read(&mut held);
            let t32 = match result {
                Ok(value) => value,
                Err(given) => {
                    let result = crn::close(held2);
                    let _t36 = match result {
                        Ok(value) => value,
                        Err(error37) => {
                            let given = error37;
                            std::mem::drop(held);
                            break 'tried1 Failed1::IoError(given);
                        }
                    };
                    std::mem::drop(held);
                    break 'tried1 Failed1::IoError(given);
                }
            };
            let given = format!("{} {}", t31, t32.as_str());
            let result = crn::close(held2);
            let _t36 = match result {
                Ok(value) => value,
                Err(error37) => {
                    let given = error37;
                    std::mem::drop(held);
                    break 'tried1 Failed1::IoError(given);
                }
            };
            std::mem::drop(held);
            return given;
        };
        match failed {
            Failed1::IoError(error38) => {
                let _error: String = error38.to_string();
                break;
            }
        }
    }
    "nowhere".to_owned()
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Writes what is still waiting, and closes the file.
    pub fn close(mut file: impl std::io::Write) -> std::io::Result<()> {
        file.flush()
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
    pub fn lines<F: std::io::BufRead>(file: &mut F) -> Lines<'_, F> {
        Lines { file, found: std::collections::VecDeque::new() }
    }

    /// A file borrowed until the last read, with any more lines that ended in a single `\r`.
    pub struct Lines<'a, F> {
        file: &'a mut F,
        found: std::collections::VecDeque<String>,
    }

    impl<F: std::io::BufRead> Iterator for Lines<'_, F> {
        type Item = std::io::Result<String>;

        /// The next line, the end of the file, or the error that stopped the read.
        fn next(&mut self) -> Option<Self::Item> {
            if self.found.is_empty() {
                let mut line = String::new();

                match self.file.read_line(&mut line) {
                    Ok(0) => return None,
                    Ok(_) if !line.as_bytes().contains(&b'\r') => return Some(Ok(line)),
                    Ok(_) if trim_crlf(&mut line) => return Some(Ok(line)),
                    Ok(_) => line = line.replace("\r\n", "\n").replace('\r', "\n"),
                    Err(error) => return Some(Err(error)),
                }
                self.found.extend(line.split_inclusive('\n').map(String::from));
            }

            self.found.pop_front().map(Ok)
        }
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

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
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

    impl<T: Repr> Repr for Shared<T> {
        fn write(&self, out: &mut String) {
            self.borrow().write(out);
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
