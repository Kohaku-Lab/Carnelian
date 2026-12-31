// Made by Carnelian from main.crn. Change that file, not this one.

//! What Rust brings along: files, writers, time and maps.

/// How often each word is there.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Tally {
    pub counts: crn::Shared<std::collections::HashMap<String, i64>>,
}

pub type TallyRef = crn::Ref<Tally>;

impl Tally {
    pub fn new(counts: crn::Shared<std::collections::HashMap<String, i64>>) -> Self {
        Self { counts }
    }
}

impl TallyRef {
    pub fn new(counts: crn::Shared<std::collections::HashMap<String, i64>>) -> Self {
        Tally::new(counts).into()
    }

    pub fn add(&self, word: &str) {
        let self_ = self.borrow();
        let counts = &self_.counts;
        let value: Option<i64> = self_.counts.borrow().get(word).map(|one| *one);
        let holds: bool = value.as_ref().is_some_and(|one| *one != 0);
        let value: i64 = if holds { value.unwrap_or_else(|| crn::nothing(52)) } else { 0 };
        let value: i64 = (crn::int(value) + 1_i64).at(52);
        let _value: Option<i64> = counts.borrow_mut().insert(word.to_owned(), value);
    }
}

impl carnelian_std::Apart for Tally {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            counts: carnelian_std::Apart::apart_in(&self.counts, copies),
        }
    }
}

pub fn write_lines(path: &std::path::PathBuf, lines: &[String]) -> Result<(), std::io::Error> {
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    for line in lines.iter().map(String::as_str) {
        let _add = add(&mut out, line)?;
    }
    let _value = std::io::Write::flush(&mut out)?;
    Ok(())
}

pub fn add<W: ::std::io::Write>(out: &mut W, line: &str) -> Result<(), std::io::Error> {
    let line: Vec<u8> = line.as_bytes().to_vec();
    let _value = std::io::Write::write_all(&mut *out, &line)?;
    let _value = std::io::Write::write_all(&mut *out, b"\n".as_slice())?;
    Ok(())
}

pub fn long_lines(path: &str, least: i64) -> Result<Vec<String>, std::io::Error> {
    Ok(lines_of(path)?.iter().map(String::as_str).filter(|&line| (line.chars().count() as i64) >= least).map(|line| line.to_owned()).collect())
}

pub fn lines_of(path: &str) -> Result<Vec<String>, std::io::Error> {
    let mut found: Vec<String> = Vec::new();
    for (number, value) in (1_i64..).zip(std::io::BufRead::lines(std::io::BufReader::new(std::fs::File::open(path)?))) {
        let line: &str = &value?;
        found.push(format!("{}: {}", number, line));
    }
    Ok(found)
}

pub fn count(path: &str) -> i64 {
    let mut total: i64 = 0;
    'done1: {
        #[allow(dead_code)]
        enum Failed1 {
            IoError(std::io::Error),
        }
        let failed: Failed1 = 'tried1: {
            let result = std::fs::File::open(path);
            let other_value = match result {
                Ok(value) => value,
                Err(error) => {
                    break 'tried1 Failed1::IoError(error);
                }
            };
            let mut other_value = std::io::BufRead::lines(std::io::BufReader::new(other_value));
            loop {
                let result = other_value.next().transpose();
                let value = match result {
                    Ok(value) => value,
                    Err(error) => {
                        break 'tried1 Failed1::IoError(error);
                    }
                };
                let Some(value) = &value else {
                    break;
                };
                let line: &str = value;
                total = (crn::int(total) + (line.chars().count() as i64)).at(40);
            }
            break 'done1;
        };
        match failed {
            Failed1::IoError(_failed) => return -1,
        }
    }
    total
}

pub fn tallied(words: &[String]) -> String {
    let tally: TallyRef = TallyRef::new(crn::shared(std::collections::HashMap::<String, i64>::new()));
    for word in words.iter().map(String::as_str) {
        tally.add(word);
    }
    let tally_ = tally.borrow();
    let mut more = tally_.counts.borrow().clone();
    drop(tally_);
    let _value: Option<i64> = more.insert("more".to_owned(), 1);
    let tally_ = tally.borrow();
    let same = &tally_.counts;
    let _value: Option<i64> = same.borrow_mut().remove("b");
    drop(tally_);
    let count: Option<i64> = tally.borrow().counts.borrow().get("a").map(|one| *one);
    let text: String = crn::repr(&count);
    let count: Option<i64> = tally.borrow().counts.borrow().get("b").map(|one| *one);
    let other_text: String = crn::repr(&count);
    let count_count_count: i64 = crn::count(tally.borrow().counts.borrow().len(), 65);
    format!("{} {} {} {}", text, other_text, count_count_count.to_string().as_str(), crn::count(more.len(), 65))
}

pub fn before_and_after() -> String {
    let mut names = std::collections::HashMap::<i64, String>::new();
    let _text: Option<String> = names.insert(1, "Ann".to_owned());
    let first: Option<String> = names.get(&1_i64).map(|one| one.as_str().to_owned());
    let _text: Option<String> = names.insert(1, "Bo".to_owned());
    let text: String = first.as_deref().unwrap_or("None").to_string();
    let name = &names.get(&1_i64).map(|one| one.as_str().to_owned());
    let other_text: String = name.as_deref().unwrap_or("None").to_string();
    let name = &names.get(&2_i64).map(|one| one.as_str().to_owned());
    format!("{} {} {}", text, other_text, name.as_deref().unwrap_or("None"))
}

pub fn whole(path: &std::path::PathBuf) -> Result<String, std::io::Error> {
    let file = std::fs::File::open(path)?;
    let mut text: Vec<u8> = b"".as_slice().to_vec();
    let mut value = std::io::Read::bytes(file);
    loop {
        let value = value.next().transpose().map(|one| one.map(i64::from))?;
        let Some(value) = value else {
            break;
        };
        let byte: i64 = value;
        let bytes: Vec<u8> = crn::to_bytes(&vec![byte], 81);
        let joined: Vec<u8> = {
            let mut joined = text;
            joined.extend_from_slice(&bytes);
            joined
        };
        text = joined;
    }
    Ok(crn::stop(crn::decode(&text), 82))
}

pub fn files(folder: &str) -> Result<i64, std::io::Error> {
    let mut names: Vec<crn::Shared<std::path::PathBuf>> = Vec::new();
    for value in std::fs::read_dir(folder)? {
        let entry = &value?;
        names.push(crn::shared(entry.path()));
    }
    for path in names.iter() {
        let _value = std::fs::remove_file(&*path.borrow())?;
    }
    Ok(names.len() as i64)
}

pub fn waited(wait: &std::time::Duration) -> bool {
    let begin = std::time::Instant::now();
    let holds: bool = &begin.elapsed() < wait && wait == &std::time::Duration::from_millis(crn::fit::<u64>(1500, 94));
    return holds && crn::count(wait.as_secs(), 94) == 1;
}

pub fn inside(folder: &str, name: &str) -> String {
    let value = std::path::PathBuf::from(folder);
    let path = value.join(name);
    let last = &path.file_name();
    let known: Option<String> = if let Some(found) = last.as_ref() {
        let found = found;
        let value = &found.to_str().map(|one| one.to_owned());
        value.clone()
    } else { None };
    format!("{} {} {} {}", known.as_deref().unwrap_or("None").to_string().as_str(), crn::bool_text(path.exists()), crn::bool_text(path.is_dir()), crn::bool_text((path.to_string_lossy()).into_owned().ends_with(name)))
}

pub fn appended(path: &str, line: &str) -> Result<(), std::io::Error> {
    let mut options = std::fs::OpenOptions::new();
    'way1: {
        let value = options.append(true);
        let _value = (*value).create(true);
        break 'way1;
    }
    let mut file = options.open(path)?;
    let line: Vec<u8> = line.as_bytes().to_vec();
    let _value = std::io::Write::write_all(&mut file, &line)?;
    Ok(())
}

pub fn says_its_version(tool: &str, words: &[String]) -> Result<bool, std::io::Error> {
    let mut asked = std::process::Command::new(tool);
    'way1: {
        let value = asked.env("LANG", "C");
        let _value = (*value).arg("--version");
        break 'way1;
    }
    for word in words.iter().map(String::as_str) {
        'way3: {
            let _value = asked.arg(word);
            break 'way3;
        }
    }
    let said = asked.output()?;
    let mut command = std::process::Command::new(tool);
    let value = command.arg("-V");
    let value = (*value).env("LANG", "C");
    let short = (*value).output()?;
    let same: bool = (&said).stdout == (&short).stdout && ((&said).stderr.len() as i64) == 0;
    return Ok((&said).status.to_owned().success() && same);
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Gives the place of an object, which no other one has meanwhile.
    pub fn place<T>(one: &Shared<T>) -> *const () {
        std::rc::Rc::as_ptr(one).cast()
    }

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct Ref<T>(pub(super) Shared<T>);

    impl<T> Clone for Ref<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for Ref<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            place(&self.0) == place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for Ref<T> {
        type Target = Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for Ref<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for Ref<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Apart for Ref<T> {
        const GOES_ROUND: bool = T::GOES_ROUND;

        /// A handle to the copy, which other handles may have by now.
        fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Pointer for Ref<T> {
        type Inside = T;

        /// A handle to a new object.
        fn begun(data: T) -> Self { Self::from(data) }

        /// The number of handles.
        fn names(&self) -> usize { carnelian_std::Pointer::names(&self.0) }

        /// Look at the data.
        fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
            carnelian_std::Pointer::look(&self.0, with)
        }

        /// Change the data.
        fn change(&self, with: impl FnOnce(&mut T)) {
            carnelian_std::Pointer::change(&self.0, with)
        }
    }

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

    /// The number as an int of the size that is needed, if it is one of them.
    pub fn fit<T: TryFrom<i64>>(number: i64, line: u32) -> T {
        match T::try_from(number) {
            Ok(number) => number,
            Err(_) => panic!("main.crn:{line}: {number} does not fit here"),
        }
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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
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

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    impl Repr for i64 {
        fn write(&self, out: &mut String) {
            *out += &self.to_string();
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
