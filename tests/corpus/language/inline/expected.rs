// Made by Carnelian from main.crn. Change that file, not this one.

pub use crn::ParseError;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub type PointRef = crn::Ref<Point>;

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl PointRef {
    pub fn new(x: f64, y: f64) -> Self {
        Point::new(x, y).into()
    }
}

impl carnelian_std::Apart for Point {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            x: carnelian_std::Apart::apart_in(&self.x, copies),
            y: carnelian_std::Apart::apart_in(&self.y, copies),
        }
    }
}

#[derive(Clone, Debug)]
pub struct OutOfRange {
    pub at: i64,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl OutOfRange {
    pub fn new(at: i64) -> Self {
        Self { at, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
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
    ParseError(crn::ParseError),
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

impl From<crn::ParseError> for ByteAtError {
    fn from(error: crn::ParseError) -> Self {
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
    let mut own: Vec<Point> = carnelian_std::Copies::of_all(points);
    move_all(&mut own, 1.0_f64);
    let first = crn::item(&own, 0, 39);
    energy(&vec![first.x, first.y])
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

    impl<T> From<Ref<T>> for Shared<T> {
        /// The shared pointer without the handle.
        fn from(object: Ref<T>) -> Self { object.0 }
    }

    impl<T> carnelian_std::own::At<T> for Ref<T> {
        /// The data to read.
        fn borrow(&self) -> carnelian_std::own::Looking<'_, T> {
            carnelian_std::own::At::borrow(&self.0)
        }

        /// The data to change.
        fn borrow_mut(&self) -> carnelian_std::own::Changing<'_, T> {
            carnelian_std::own::At::borrow_mut(&self.0)
        }

        /// The position of this object.
        fn trail(&self) -> Option<carnelian_std::own::Trail<'_>> {
            carnelian_std::own::At::trail(&self.0)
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
