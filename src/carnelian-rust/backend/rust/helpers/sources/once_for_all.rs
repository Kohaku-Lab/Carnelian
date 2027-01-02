//! One initialization for all reading threads.

/// Makes a constant once and gives each reading thread its own handle to the data.
pub fn once_for_all<T: Clone, H>(
    seed: &std::sync::OnceLock<T>,
    make: impl FnOnce() -> H,
    snapshot: impl FnOnce(&H) -> T,
    wrap: impl FnOnce(T) -> H,
) -> H {
    let mut first = None;
    let data = seed.get_or_init(|| {
        let value = make();
        let data = snapshot(&value);
        first = Some(value);
        data
    });

    first.unwrap_or_else(|| wrap(data.clone()))
}
