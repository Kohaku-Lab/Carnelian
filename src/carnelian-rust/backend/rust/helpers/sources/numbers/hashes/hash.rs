//! Numbers by which a dict finds things.

/// What has a number that is the same for all that is equal to it.
pub trait Hashed {
    /// The number. That of an int is the one of Python.
    fn hashed(&self) -> i64;
}

/// The modulus of Python integer hashes on a 64-bit machine.
const MODULUS: i64 = (1 << 61) - 1;

impl Hashed for u64 {
    fn hashed(&self) -> i64 {
        (*self % MODULUS as u64) as i64
    }
}

impl Hashed for i64 {
    fn hashed(&self) -> i64 {
        match *self % MODULUS {
            -1 => -2,
            number => number,
        }
    }
}

impl Hashed for bool {
    fn hashed(&self) -> i64 {
        i64::from(*self)
    }
}

impl Hashed for [u8] {
    fn hashed(&self) -> i64 {
        let mut state = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(self, &mut state);
        std::hash::Hasher::finish(&state) as i64
    }
}

impl Hashed for str {
    fn hashed(&self) -> i64 {
        self.as_bytes().hashed()
    }
}

/// The number of a value.
pub fn hash<T: Hashed + ?Sized>(value: &T) -> i64 {
    value.hashed()
}
