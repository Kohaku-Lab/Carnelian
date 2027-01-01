//! Exponential notation and significant figures.

/// Uses the rounded exponent to select fixed or exponential notation.
pub fn scientific(number: f64, digits: usize, code: &str, alternate: bool) -> String {
    let upper = matches!(code, "G" | "E");
    let general = matches!(code, "G" | "g");
    if !number.is_finite() {
        let text = number.to_string();
        return if upper { text.to_ascii_uppercase() } else { text.to_ascii_lowercase() };
    }

    let places = digits.saturating_sub(usize::from(general));
    let shown = format!("{number:.places$e}");
    let (fraction, exponent) = shown.split_once('e').expect("scientific notation");
    let power: i32 = exponent.parse().expect("decimal exponent");
    let fixed = general && (-4..=places as i32).contains(&power);
    let mut out = if fixed {
        let after = (places as i32 - power) as usize;
        format!("{number:.after$}")
    } else {
        fraction.to_owned()
    };

    if alternate && !out.contains('.') {
        out.push('.');
    } else if general && !alternate && out.contains('.') {
        let shortened = out.trim_end_matches('0').trim_end_matches('.');
        out.truncate(shortened.len());
    }
    if !fixed {
        out.push(if upper { 'E' } else { 'e' });
        out += &format!("{power:+03}");
    }
    out
}
