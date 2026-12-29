//! Title case for texts.

/// A text with the first cased character of each word uppercased and following cased characters lowercased.
pub fn title(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cased = false;

    for one in text.chars() {
        if !(one.is_uppercase() || one.is_lowercase()) {
            out.push(one);
            cased = false;
            continue;
        }

        if cased {
            out.extend(one.to_lowercase());
            continue;
        }

        let mut upper = one.to_uppercase();
        if let Some(first) = upper.next() {
            out.push(first);
        }
        for rest in upper {
            out.extend(rest.to_lowercase());
        }
        cased = true;
    }
    out
}
