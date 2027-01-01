//! A user-defined length used by the language.

/// Zero is a valid length, but a negative one cannot describe a collection.
pub fn valid_length<T: Ord + From<i32>>(n: T, line: u32) -> T {
    if n < T::from(0) {
        panic!("{FILE}:{line}: __len__() returned a negative length");
    }
    n
}
