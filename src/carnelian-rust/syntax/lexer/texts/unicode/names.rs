//! Unicode 16.0 character names and aliases for `\N{...}`.

/// Independently readable blocks of sorted names, indexed by the first name in each block.
const DATA: &[u8] = include_bytes!("names.bin");

/// The byte offset of block `i`.
fn start(i: usize) -> usize {
    let at = 4 * i;
    u32::from_le_bytes([DATA[at], DATA[at + 1], DATA[at + 2], DATA[at + 3]]) as usize
}

/// The suffixes of one block, each with its prefix length and code point.
fn entries(i: usize) -> impl Iterator<Item = (usize, &'static [u8], u32)> {
    let mut rest = &DATA[start(i)..start(i + 1)];
    std::iter::from_fn(move || {
        let [shared, size, a, b, c, tail @ ..] = rest else { return None };
        let (suffix, next) = tail.split_at(*size as usize);
        rest = next;
        Some((*shared as usize, suffix, u32::from_le_bytes([*a, *b, *c, 0])))
    })
}

/// The character with this name, ignoring ASCII case.
pub(in crate::syntax::lexer::texts) fn character(name: &str) -> Option<char> {
    let name = name.to_ascii_uppercase();
    if let Some(hex) = name.strip_prefix("CJK UNIFIED IDEOGRAPH-") {
        return ideograph(hex);
    }

    let (mut lo, mut hi) = (0, start(0) / 4 - 1);
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if entries(mid).next()?.1 <= name.as_bytes() {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let mut word = Vec::new();
    for (shared, suffix, code) in entries(lo) {
        word.truncate(shared);
        word.extend_from_slice(suffix);
        if word == name.as_bytes() {
            return char::from_u32(code);
        }
    }
    None
}

/// The assigned unified ideographs with algorithmic names in Unicode 16.0.
fn ideograph(hex: &str) -> Option<char> {
    if !(4..=5).contains(&hex.len())
        || hex.starts_with('0')
        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    let code = u32::from_str_radix(hex, 16).ok()?;

    let assigned = [
        0x3400..=0x4dbf,
        0x4e00..=0x9fff,
        0x20000..=0x2a6df,
        0x2a700..=0x2b739,
        0x2b740..=0x2b81d,
        0x2b820..=0x2cea1,
        0x2ceb0..=0x2ebe0,
        0x2ebf0..=0x2ee5d,
        0x30000..=0x3134a,
        0x31350..=0x323af,
    ];

    char::from_u32(code).filter(|_| assigned.iter().any(|range| range.contains(&code)))
}

/// A name one mistyped letter away, only for diagnostics.
pub(in crate::syntax::lexer::texts) fn suggestion(name: &str) -> Option<String> {
    let wanted = name.to_ascii_uppercase();
    let mut word = Vec::new();
    for i in 0..start(0) / 4 - 1 {
        for (shared, suffix, _) in entries(i) {
            word.truncate(shared);
            word.extend_from_slice(suffix);
            if near(&word, wanted.as_bytes()) {
                return String::from_utf8(word).ok();
            }
        }
    }
    None
}

/// Whether one insertion, deletion, replacement or transposition suffices.
fn near(a: &[u8], b: &[u8]) -> bool {
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }

    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Less => a == &b[1..],
        std::cmp::Ordering::Greater => &a[1..] == b,
        std::cmp::Ordering::Equal => {
            a.get(1..) == b.get(1..)
                || a.len() >= 2 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]
        }
    }
}
