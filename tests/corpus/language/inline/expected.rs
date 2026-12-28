// Made by Carnelian from main.crn. Change that file, not this one.

pub use crn::ParseError;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug)]
pub struct OutOfRange {
    pub at: i64,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl OutOfRange {
    pub fn new(at: i64) -> Self {
        Self { at, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
        self
    }
}

impl std::fmt::Display for OutOfRange {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "OutOfRange(at={:?})", self.at)
    }
}

impl std::error::Error for OutOfRange {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

#[derive(Debug)]
pub enum ByteAtError {
    OutOfRange(OutOfRange),
    ParseError(ParseError),
}

impl std::fmt::Display for ByteAtError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ByteAtError::OutOfRange(error) => error.fmt(out),
            ByteAtError::ParseError(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for ByteAtError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ByteAtError::OutOfRange(error) => error.source(),
            ByteAtError::ParseError(error) => error.source(),
        }
    }
}

impl From<OutOfRange> for ByteAtError {
    fn from(error: OutOfRange) -> Self {
        ByteAtError::OutOfRange(error)
    }
}

impl From<ParseError> for ByteAtError {
    fn from(error: ParseError) -> Self {
        ByteAtError::ParseError(error)
    }
}

/// The sum of all squares.
pub fn energy(data: &[f64]) -> f64 {
    data.iter().map(|x| x * x).sum()
}

pub fn move_all(points: &mut Vec<Point>, by: f64) {
    // Rust keeps its comments and its empty lines.
    for point in points {
        point.x += by;

        point.y -= by;
    }
}

pub fn byte_at(text: &str, at: i64) -> Result<i64, ByteAtError> {
    let place = usize::try_from(at).map_err(|_| OutOfRange::new(at))?;
    let quote = '"';
    match text.as_bytes().get(place) {
        Some(byte) if *byte != quote as u8 => Ok(i64::from(*byte)),
        _ => Err(OutOfRange::new(at).into()),
    }
}

pub fn moved(points: &[Point]) -> f64 {
    let mut own = points.to_vec();
    move_all(&mut own, 1.0);
    let _ = crn::item(&own, 0, 39);
    energy(&vec![crn::item(&own, 0, 40).x, crn::item(&own, 0, 40).y])
}

/// A text of Rust keeps every space, also at the end of a line.
pub fn as_written() -> String {
    let marks = ['"', '\'', '\\'];
    let raw = r#"a "   
  b
c
            d"#;
    /* " */ // "
    let joined = "d \
            e";
    format!("{raw}|{joined}|{}", marks.len())
}

mod crn {
    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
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
}
