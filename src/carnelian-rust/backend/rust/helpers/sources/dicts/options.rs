//! Extra arguments of a call.

/// Joins named arguments, stopping at a name already given by position or by name.
pub fn options<T>(
    parts: impl IntoIterator<Item = carnelian_std::Dict<String, T>>,
    reserved: &[&str],
    line: u32,
) -> carnelian_std::Dict<String, T> {
    let mut out = carnelian_std::Dict::new();
    for part in parts {
        for (key, value) in part {
            if reserved.contains(&key.as_str()) || out.contains_key(&key) {
                panic!("{FILE}:{line}: `{key}` is given twice");
            }
            out.insert(key, value);
        }
    }
    out
}
