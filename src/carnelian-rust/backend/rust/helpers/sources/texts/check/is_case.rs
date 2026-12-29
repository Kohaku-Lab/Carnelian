//! Checking whether all cased characters in a text are uppercase or lowercase.

/// Whether a text has at least one cased character and all cased characters match `upper`.
pub fn is_case(text: &str, upper: bool) -> bool {
    let mut cased = false;
    for one in text.chars() {
        let is_up = one.is_uppercase();
        let is_low = one.is_lowercase();
        let is_title = !is_up && !is_low && one.to_lowercase().ne([one]);
        if !(is_up || is_low || is_title) {
            continue;
        }

        if (upper && !is_up) || (!upper && !is_low) {
            return false;
        }
        cased = true;
    }
    cased
}
