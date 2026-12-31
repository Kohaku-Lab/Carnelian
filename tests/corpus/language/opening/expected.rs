// Made by Carnelian from main.crn. Change that file, not this one.

//! Files that a `with` opens and closes, and what comes from Rust in one.

#[derive(Clone, Debug)]
pub struct Bad {
    pub path: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
    __prior: Vec<crn::Prior>,
}

impl Bad {
    pub fn new(path: String) -> Self {
        Self { path, __prior: Vec::new(), cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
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

#[allow(dead_code)]
impl Bad {
    pub fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {
        self.__prior.iter().map(|value| value.as_ref() as _)
    }
    #[doc(hidden)]
    pub fn __history(self) -> Vec<crn::Prior> {
        let mut history = self.__prior.clone();
        history.insert(0, std::sync::Arc::new(self));
        history
    }

    #[doc(hidden)]
    pub fn __during(mut self, mut earlier: Vec<crn::Prior>, append: bool) -> Self {
        if append { self.__prior.append(&mut earlier); }
        else { earlier.append(&mut self.__prior); self.__prior = earlier; }
        self
    }
}
impl crn::Pending for Bad {
    fn error(&self) -> &dyn std::error::Error { self }
    fn history(self) -> Vec<crn::Prior> { self.__history() }
}
impl crn::Cleanup for Bad {
    fn earlier(self, history: Vec<crn::Prior>) -> Self { self.__during(history, false) }
}

pub fn save(path: &str, words: &[String]) -> Result<(), std::io::Error> {
    let mut held = crn::open_to(path, false)?;
    let left: Result<_, std::io::Error> = 'close1: {
        for word in words.iter().map(String::as_str) {
            let t15: String = word.to_owned() + "\n";
            if let Err(error17) = crn::write(&mut held, &t15) {
                break 'close1 Err(error17.into());
            }
        }
        Ok(())
    };
    crn::closed(left, |_, _| crn::close(held))?;
    Ok(())
}

pub fn more(path: &str, word: &str) -> Result<(), Bad> {
    let mut held = crn::open_to(path, true).map_err(|error| Bad::new(path.to_owned()).because(error))?;
    let left = 'close1: {
        let result = crn::write(&mut held, word);
        let _t8 = match result {
            Ok(value) => value,
            Err(error9) => {
                let t11: Bad = Bad::new(path.to_owned()).because(error9);
                break 'close1 Some(t11);
            }
        };
        None
    };
    let result = crn::close(held);
    let _t13 = match result {
        Ok(value) => value,
        Err(error14) => {
            return Err({ let closing = Bad::new(path.to_owned()).because(error14); let prior = left; match prior { Some(earlier) => crn::during(closing, earlier), _ => closing } });
        }
    };
    if let Some(value) = left {
        return Err(value);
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
        let left: Result<_, std::io::Error> = 'close2: {
            let result = crn::read(&mut held);
            let t10 = match result {
                Ok(value) => value,
                Err(error11) => {
                    break 'close2 Err(error11.into());
                }
            };
            if let Err(error13) = crn::write(&mut held2, &t10) {
                break 'close2 Err(error13.into());
            }
            Ok(())
        };
        crn::closed(left, |_, _| crn::close(held2))?;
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
    let t13: String = crn::repr(&first);
    let t14: Vec<String> = crn::words(&rest).into_iter().map(|line| line.to_owned()).collect();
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
            Err(error6) => {
                break 'tried1 Failed1::IoError(error6);
            }
        };
        return t5;
    };
    match failed {
        Failed1::IoError(_error7) => "not there".to_owned(),
    }
}

pub fn by_rust(path: &std::path::PathBuf) -> Result<(), std::io::Error> {
    let mut held = std::fs::File::create(path)?;
    let left: Result<_, std::io::Error> = 'close1: {
        let t6: &[u8] = b"raw".as_slice();
        if let Err(error8) = std::io::Write::write_all(&mut held, t6) {
            break 'close1 Err(error8.into());
        }
        Ok(())
    };
    crn::closed(left, |_, _| crn::close(held))?;
    let mut held2 = crn::open(path)?;
    println!("{}", crn::read(&mut held2)?.as_str());
    std::mem::drop(held2);
    Ok(())
}

pub fn filled(path: &std::path::PathBuf, words: &[String]) -> Result<(), std::io::Error> {
    let mut held = std::io::BufWriter::new(std::fs::File::create(path)?);
    let left: Result<_, std::io::Error> = 'close1: {
        for word in words.iter().map(String::as_str) {
            let t16: Vec<u8> = word.as_bytes().to_vec();
            if let Err(error18) = std::io::Write::write_all(&mut held, &t16) {
                break 'close1 Err(error18.into());
            }
        }
        Ok(())
    };
    crn::closed(left, |_, _| crn::close(held))?;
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
                    Err(error10) => {
                        break 'tried1 Failed1::IoError(error10);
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
                        Err(error19) => {
                            break 'tried1 Failed1::IoError(error19);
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
            let left = 'close1: {
                let result = crn::write(&mut held, "lost");
                let _t6 = match result {
                    Ok(value) => value,
                    Err(error7) => {
                        break 'close1 Some(error7);
                    }
                };
                None
            };
            let result = crn::close(held);
            let _t9 = match result {
                Ok(value) => value,
                Err(error10) => {
                    break 'tried1 Failed1::IoError({ let closing = error10; let prior = left; match prior { Some(earlier) => crn::during(closing, earlier), _ => closing } });
                }
            };
            if let Some(value) = left {
                break 'tried1 Failed1::IoError(value);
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
                Err(error17) => {
                    break 'tried1 Failed1::IoError(error17);
                }
            };
            let mut held2 = t16;
            enum After3<T0, T1, T2> {
                Error(T0),
                Continue(T1),
                Return(T2),
            }
            let left = 'close3: {
                let mut t19 = crn::lines(&mut held);
                loop {
                    let result = t19.next().transpose();
                    let t20 = match result {
                        Ok(value) => value,
                        Err(error21) => {
                            break 'close3 After3::Error(error21);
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
                        Err(error28) => {
                            break 'close3 After3::Error(error28);
                        }
                    };
                }
                if again == 1 {
                    break 'close3 After3::Continue(());
                }
                let t31: String = again.to_string();
                let result = crn::read(&mut held);
                let t32 = match result {
                    Ok(value) => value,
                    Err(error33) => {
                        break 'close3 After3::Error(error33);
                    }
                };
                let t34: String = format!("{} {}", t31, t32.as_str());
                break 'close3 After3::Return(t34);
            };
            let result = crn::close(held2);
            let _t36 = match result {
                Ok(value) => value,
                Err(error37) => {
                    break 'tried1 Failed1::IoError({ let closing = error37; let prior = left; match prior { After3::Error(earlier) => crn::during(closing, earlier), _ => closing } });
                }
            };
            match left {
                After3::Error(value) => {
                    break 'tried1 Failed1::IoError(value);
                }
                After3::Continue(_) => continue 'way1,
                After3::Return(value) => return value,
            }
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

    /// An earlier error that can travel with an IO error or a worker result.
    pub type Prior = std::sync::Arc<dyn std::error::Error + Send + Sync>;

    /// An earlier error retained on this thread, possibly from a portable context.
    #[derive(Clone, Debug)]
    pub enum LocalPrior {
        Local(std::rc::Rc<dyn std::error::Error>),
        Portable(Prior),
    }

    impl LocalPrior {
        /// The original concrete error.
        pub fn error(&self) -> &(dyn std::error::Error + 'static) {
            match self {
                Self::Local(value) => value.as_ref(),
                Self::Portable(value) => value.as_ref(),
            }
        }
    }

    /// An IO error with the other errors that were in flight when it occurred.
    #[derive(Debug)]
    struct Closing {
        error: std::io::Error,
        earlier: Vec<Prior>,
    }

    impl std::fmt::Display for Closing {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Display::fmt(&self.error, out)
        }
    }

    impl std::error::Error for Closing {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            self.error.source()
        }
    }

    /// Earlier errors in exit order, independent of an explicit cause.
    #[allow(dead_code)]
    pub trait Contexts {
        /// Every earlier error, including earlier cleanups.
        fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)>;
    }

    impl Contexts for std::io::Error {
        fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {
            io_previous(self).iter().map(|error| error.as_ref() as _)
        }
    }

    /// A writer's earlier errors, without interpreting a foreign IO payload.
    #[allow(dead_code)]
    pub fn io_previous(error: &std::io::Error) -> &[Prior] {
        let closing = error.get_ref().and_then(|e| e.downcast_ref::<Closing>());
        closing.map_or(&[], |e| e.earlier.as_slice())
    }

    /// The error of a writer, with its previous errors and those of the other branches.
    #[allow(dead_code)]
    pub fn io_failed(error: std::io::Error, mut earlier: Vec<Prior>, append: bool) -> std::io::Error {
        if earlier.is_empty() {
            return error;
        }

        let kind = error.kind();

        let error = match error.downcast::<Closing>() {
            Ok(mut closing) => {
                if append {
                    closing.earlier.append(&mut earlier);
                    earlier = closing.earlier;
                } else {
                    earlier.append(&mut closing.earlier);
                }
                closing.error
            }
            Err(error) => error,
        };

        std::io::Error::new(kind, Closing { error, earlier })
    }

    /// The recorded class name and message of an error that cannot cross a thread boundary.
    #[derive(Debug)]
    pub struct Recorded(pub &'static str, pub String);

    impl std::fmt::Display for Recorded {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str(&self.1)
        }
    }

    impl std::error::Error for Recorded {}

    /// The value a manager sees and the history retained if closing fails.
    pub trait Pending {
        /// The error as others see it.
        fn error(&self) -> &dyn std::error::Error;
        /// The error itself, and those that came before it.
        fn history(self) -> Vec<Prior>;
    }

    /// A cleanup error that can take a portable history.
    pub trait Cleanup {
        /// The same error, after those of `history`.
        fn earlier(self, history: Vec<Prior>) -> Self;
    }

    impl Pending for std::io::Error {
        fn error(&self) -> &dyn std::error::Error { self }
        fn history(self) -> Vec<Prior> {
            let mut previous = io_previous(&self).to_vec();
            previous.insert(0, std::sync::Arc::new(self));
            previous
        }
    }

    impl Cleanup for std::io::Error {
        fn earlier(self, history: Vec<Prior>) -> Self { io_failed(self, history, false) }
    }

    /// A failed cleanup supersedes but does not discard the pending failure.
    #[allow(dead_code)]
    pub fn during<C: Cleanup>(closing: C, previous: impl Pending) -> C {
        closing.earlier(previous.history())
    }

    /// Closes a completed result before resuming the original transfer.
    #[allow(dead_code)]
    pub fn closed<T, E, U, C>(left: Result<T, E>, close: impl FnOnce(bool, Option<&dyn std::error::Error>) -> Result<U, C>) -> Result<T, E>
    where E: Pending + From<C>, C: Cleanup {
        let error = left.as_ref().err().map(Pending::error);
        match close(error.is_some(), error) {
            Ok(_) => left,
            Err(closing) => Err(match left {
                Ok(_) => closing,
                Err(earlier) => during(closing, earlier),
            }.into()),
        }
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
        Lines { file, plain: 0 }
    }

    /// A file borrowed up to the end of each line returned.
    pub struct Lines<'a, F> {
        file: &'a mut F,
        /// Bytes of complete LF lines in the current buffer.
        plain: usize,
    }

    impl<F: std::io::BufRead> Iterator for Lines<'_, F> {
        type Item = std::io::Result<String>;

        /// The next line, the end of the file, or the error that stopped the read.
        #[inline]
        fn next(&mut self) -> Option<Self::Item> {
            if self.plain == 0 {
                return self.line().transpose();
            }

            let mut line = String::new();
            match self.file.read_line(&mut line) {
                Ok(count) => {
                    self.plain -= count;
                    Some(Ok(line))
                }
                Err(error) => {
                    self.plain = 0;
                    Some(Err(error))
                }
            }
        }
    }

    impl<F: std::io::BufRead> Lines<'_, F> {
        /// Takes just one line, even if the following line is already in the buffer.
        fn line(&mut self) -> std::io::Result<Option<String>> {
            let mut bytes = Vec::new();
            loop {
                let block = match self.file.fill_buf() {
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    other => other?,
                };
                if block.is_empty() {
                    if bytes.is_empty() {
                        return Ok(None);
                    }
                    break;
                }

                let prefix = if block.contains(&b'\r') {
                    block.split(|&b| b == b'\r').next().unwrap_or_default()
                } else {
                    block
                };
                self.plain = prefix.iter().rposition(|&b| b == b'\n').map_or(0, |at| at + 1);
                if self.plain > 0 {
                    self.plain -= self.file.read_until(b'\n', &mut bytes)?;
                    break;
                }

                let count = prefix.len();
                if count < block.len() {
                    bytes.extend_from_slice(&block[..=count]);
                    *bytes.last_mut().unwrap() = b'\n';
                    self.file.consume(count + 1);
                    self.after_cr()?;
                    break;
                }
                bytes.extend_from_slice(block);
                self.file.consume(count);
            }

            String::from_utf8(bytes)
                .map(Some)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.utf8_error()))
        }

        /// The LF of a CRLF pair may begin the next buffer.
        fn after_cr(&mut self) -> std::io::Result<()> {
            loop {
                let block = match self.file.fill_buf() {
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    other => other?,
                };
                if block.first() == Some(&b'\n') {
                    self.file.consume(1);
                }
                return Ok(());
            }
        }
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

    /// Whether Python writes this character without an escape.
    fn is_printable(one: char) -> bool {
        if one.is_ascii() {
            return !one.is_ascii_control();
        }
        let code = one as u32;
        let after = PRINTABLE.partition_point(|&(start, _)| start <= code);
        let (mut start, lengths) = PRINTABLE[after - 1];

        let mut shown = true;
        let mut length = 0;

        for &digit in lengths {
            length = length * 16 + u32::from(digit.to_ascii_uppercase() - b'A');
            if digit.is_ascii_uppercase() {
                start += length;
                if code < start {
                    return shown;
                }
                shown = !shown;
                length = 0;
            }
        }
        shown
    }

    /// Python 3.13 printable runs (Unicode 15.1.0), from scripts/printable.py.
    const PRINTABLE: &[(u32, &[u8])] = &[
        (32, b"fPcCMBcmKCGEHBBBbEBbiNBcGCdCCDBdHIbLEGbBbGBmA"),
        (1758, b"dACdLCgFOdLCdBCPBbMCBBLFbPJeKBkBBICCCbGBH"),
        (2482, b"BDECJCCCEIBECBFCbJCDBGECCbGBHBCBC"),
        (2616, b"CCBBFECCDDBHEBBHbBKDBJBDBbGBHBCBF"),
        (2748, b"KBDBDCBPECMHHBDBICCCbGBHBCBFCJCC"),
        (2891, b"DHDECBFCbCKCBGDDBEDCBBBCDCDDDMEF"),
        (3014, b"DBECBGBObFFNBDBbHBbACJBDBEHCBDCBCE"),
        (3174, b"KHbGBDBbHBKBFCJBDBEHCGCBECKBDMNBD"),
        (3346, b"dDBDBGEbACbKBDBbCDbIBJBBCHDBEGBBBIGK"),
        (3570, b"DMdKEbNcFCBBBFBbIBBBbHCFBBBHBKCEcAeIBcE"),
        (3953, b"cHBcEBPBNcFmGBBFBCbhJBECHBBBECcJBECcBBE"),
        (4792, b"HBBBECPBdJBECeDCcADbKGfGCGCciABbMDfJHbGJbI"),
        (5952, b"bEMNBDBCMfOCKGKGOBLGfJHcLFeGKbPBMEMEB"),
        (6468, b"cKCFLcMEbKGLDdOCeBBbNCLGKGOCbPdBeNDcPBhEIdM"),
        (7227, b"PDdMHcLCLIcLFcbGCGCcGCGCIBBBBBBBbPCdFBP"),
        (8134, b"OCGBbDCDBJbBbIIcPbBCCbLBNDcBPcBPiMEcjHbJLbFhbE"),
        (11126, b"cABbfNFcNBBFBCdIHCObIJHBHBHBHBHBHBHBH"),
        (11744, b"hOcCbKBfJMnGbKbABdPBfGCgHFcLBfOBfELdABhcgNDdHJbfMbElI"),
        (42752, b"mLFCBBBFbIdLDKGdIIeGIMGhELbODeOBLEcBBdHJO"),
        (43600, b"KCgHbIbMKGCGCGJHBHBdMEhOCKGclkEMbHEdBcbaEbgOCgK"),
        (64256, b"HMFFbKBFBBBCBCBhNbAblNCdGHBcAcKGdDBbDBEEF"),
        (65142, b"iHElODGCGCGCDDHBHNCCMBbKBbDBCBPCOcChL"),
        (65792, b"DEcNDfIBNDBcPcOiCbNDdBPbMEcEJbOFcLFbOBcFEOcKjO"),
        (66720, b"KGcEEcEEcIIdELMBPBHBCBLBPBHBCeDbdHJbGKI"),
        (67456, b"GBcKBJeFGCBBcMBCDBCbHBeIIJdAbDBCFcBDbLFB"),
        (67968, b"dIEbECdCBCFIBDBbNCDEKHJHeAcAcHEMJdGDbNCbL"),
        (68472, b"bKHEMHfAeJdHdDNdDHcOIKbcGbPBcKBDCCeLcLIcKbGbKcGbM"),
        (69600, b"bHJeOEcEJdOBFNbJHKGdFBbCIcHJgABbELbCBcPdOHBB"),
        (70282, b"EBPBLGdLFKGEBICCCbGBHBCBFBKCCCDCB"),
        (70487, b"BFHCHDFiLfMBFbOeIIKkGdGCcGcCeFLKGNbDdKGKdGbL"),
        (71453, b"PEbHlJdMgEfDMICBCIBCBbOBCCMJKeGICcOCLbLeI"),
        (72272, b"fDNeJHKpGJBcNBOKbNDcACbGBOeJHBCBcMDBBCBJ"),
        (73040, b"KGGBCBcFBCBGHKbdGbJHbBBcJDbMfGBPdCNdjLgGgPBF"),
        (74880, b"mEkeMgDNedAbAbGpkKceHcblJcdJHbPBKEfBBKGbOCGKeGKKBHBbF"),
        (93053, b"bDclAfLgFeLEdJHbBeAFLCObhpIIenGcKJccoHEBHBCBbcDPBbND"),
        (110933, b"BOEIbiMjaEgLFNDJHKCEbcgAcOCbHJhEdMpGKcHCeKIhAbFeG"),
        (119488, b"bEMbEMfHJbJiHfFBeHBCCBCCCEBMBBBHBeBBECI"),
        (120086, b"HBbMBEBFBBDHBbfECbcECclOPFBPefAbPGGnFHBbBCH"),
        (122915, b"CBFFdOcBBhAcNDOCKECbeAbPbBdKFBbnAcKcoGHBEBCBP"),
        (124928, b"mFCbAcJeMEKECdbBeEeMdNmCEBbLBCBBCBBKBEBBBB"),
        (126530, b"BEBBBBBBDBCBBCBBBBBBBBBBCBBCEBH"),
        (126580, b"EBEBBBKBbBFDBFBbBdECbaOcMEgEMPCPBPBcFKkO"),
        (127462, b"bNNcMEJHCOGjKdnIEbBDNDhHEfPGMEBPMEdIIKGcI"),
        (129168, b"bOCCeObfEMOCNDJHcOBHIOEJHJHjDBdHcFKeaGkgoAcAbadK"),
        (177984, b"nOCbgiCObndBPcgOjkCcbOfoCbdeLFbagAknnfApA"),
    ];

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
#[doc(hidden)]
#[allow(unused_imports)]
pub mod __crn_contexts { pub use super::crn::{Prior, LocalPrior, Recorded, Contexts, io_previous, io_failed, Pending, Cleanup, during, closed}; }
#[allow(unused_imports)]
pub use crn::Contexts;
