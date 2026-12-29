//! Expanding tab characters to spaces at tab stops.

/// Replaces each `\t` with spaces up to the next multiple of `tabsize`.
pub fn expandtabs(text: &str, tabsize: i64) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column: usize = 0;

    for one in text.chars() {
        match one {
            '\n' | '\r' => {
                out.push(one);
                column = 0;
            }

            '\t' => {
                if tabsize > 0 {
                    let step = tabsize as usize;
                    let spaces = step - (column % step);
                    out.extend(std::iter::repeat(' ').take(spaces));
                    column += spaces;
                }
            }

            _ => {
                out.push(one);
                column += 1;
            }
        }
    }
    out
}
