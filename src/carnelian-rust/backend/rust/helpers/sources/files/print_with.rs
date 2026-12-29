//! Writing values with a separator and a line ending.

/// Prints the values with their options in the order supplied.
pub fn print_with(values: &[&dyn std::fmt::Display], first: &str, last: &str, end_first: bool) {
    let (sep, end) = if end_first { (last, first) } else { (first, last) };
    let mut line = String::new();
    for (at, value) in values.iter().enumerate() {
        if at != 0 {
            line.push_str(sep);
        }
        std::fmt::Write::write_fmt(&mut line, format_args!("{value}")).unwrap();
    }
    print!("{line}{end}");
}
