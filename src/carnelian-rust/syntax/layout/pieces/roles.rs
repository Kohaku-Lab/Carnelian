//! What each piece does in its line: the spaces around it, and how well the line ends there.

use crate::syntax::layout::pieces::{Kind, Leaf};

/// How well a line ends at a `for` or an `if` that belongs to one, between brackets.
pub const EACH: u8 = 20;
/// Behind a comma.
pub const COMMA: u8 = 18;
/// At the `if` and the `else` of a value.
pub const CHOICE: u8 = 16;
/// At `and` and `or`.
const LOGIC: u8 = 14;
/// At a comparison.
const COMPARED: u8 = 10;
/// At the `.` of a call behind another one.
pub const DOT: u8 = 1;

/// How well a line ends before each operator.
const OPERATORS: [(&str, u8); 18] = [
    ("==", COMPARED),
    ("!=", COMPARED),
    ("<", COMPARED),
    ("<=", COMPARED),
    (">", COMPARED),
    (">=", COMPARED),
    ("|", 9),
    ("^", 8),
    ("&", 7),
    ("<<", 6),
    (">>", 6),
    ("+", 5),
    ("-", 5),
    ("*", 4),
    ("/", 4),
    ("//", 4),
    ("%", 4),
    ("**", 2),
];

/// What stands around some pieces.
#[derive(Default)]
struct Around {
    /// Between the brackets of a call or of parameters.
    is_call: bool,
    /// Between those of `a[1:2]`, and whether the parts of that are more than names and numbers.
    slice: Option<bool>,
    /// Whether a `:` stands before this and behind the last comma, so a `=` belongs to a type.
    has_type: bool,
    lambdas: usize,
    /// Between `for` and `in`.
    is_target: bool,
}

/// Finds the partners of brackets, the places where the line can end, and the spaces.
pub fn settle(leaves: &mut [Leaf]) {
    pair(leaves);
    walk(leaves, |leaves, at, here| {
        (leaves[at].before, leaves[at].behind) = places(leaves, at, here);
    });

    // Whether nothing stands between the last piece and this one.
    let mut is_tight = true;
    walk(leaves, |leaves, at, here| {
        let (has_space, tight) = space(leaves, at, here);
        leaves[at].has_space = has_space && !is_tight;
        is_tight = tight;
    });
}

/// Goes through the pieces, each with what stands around it.
fn walk(leaves: &mut [Leaf], mut each: impl FnMut(&mut [Leaf], usize, &Around)) {
    let mut around = vec![Around::default()];
    for at in 0..leaves.len() {
        if leaves[at].kind == Kind::Comment {
            continue;
        }
        if leaves[at].kind == Kind::Close && around.len() > 1 {
            around.pop();
        }

        each(leaves, at, &around[around.len() - 1]);
        pass(leaves, at, &mut around);
    }
}

/// Gives each bracket its partner, and says whether the pair belongs to what stands before it.
fn pair(leaves: &mut [Leaf]) {
    let mut open: Vec<usize> = Vec::new();
    for at in 0..leaves.len() {
        match leaves[at].kind {
            Kind::Name
                if leaves[at].is("fallback")
                    && before(leaves, at).is_some_and(Leaf::ends_value) =>
            {
                leaves[at].kind = Kind::Keyword;
            }

            Kind::Open => {
                leaves[at].is_trailer = before(leaves, at).is_some_and(Leaf::ends_value);
                open.push(at);
            }

            Kind::Close => {
                if let Some(begin) = open.pop() {
                    leaves[at].is_trailer = leaves[begin].is_trailer;
                    (leaves[at].partner, leaves[begin].partner) = (leaves[begin].id, leaves[at].id);
                }
            }
            _ => {}
        }
    }
}

/// The piece before this one.
fn before(leaves: &[Leaf], at: usize) -> Option<&Leaf> {
    leaves[..at].iter().rev().find(|leaf| leaf.kind != Kind::Comment)
}

/// The piece behind this one.
fn behind(leaves: &[Leaf], at: usize) -> Option<&Leaf> {
    leaves[at + 1..].iter().find(|leaf| leaf.kind != Kind::Comment)
}

/// Whether an operator has nothing on its left, as in `-x` and `*rest`.
fn is_alone(leaves: &[Leaf], at: usize) -> bool {
    ["-", "+", "~", "*", "**"].iter().any(|sign| leaves[at].is(sign))
        && !before(leaves, at).is_some_and(Leaf::ends_value)
}

/// Whether a space stands before a piece, and whether none stands behind it.
fn space(leaves: &[Leaf], at: usize, here: &Around) -> (bool, bool) {
    let (leaf, last) = (&leaves[at], before(leaves, at));
    let is_import = leaves[0].is("from");

    match leaf.text.as_str() {
        _ if leaf.kind == Kind::Text => (true, false),
        _ if leaf.kind == Kind::Close => (false, false),
        _ if leaf.kind == Kind::Open => (!leaf.is_trailer, true),
        "," => (false, false),
        ":" if here.lambdas > 0 => (false, false),
        ":" => match here.slice {
            Some(is_wide) => (is_wide || last.is_some_and(|last| last.is(",")), !is_wide),
            None => (false, false),
        },

        "." | "..." if is_import => {
            let is_first = last.is_some_and(|last| last.is("from"));
            (is_first, !behind(leaves, at).is_some_and(|next| next.is("import")))
        }
        "." => (false, true),
        "=" if here.is_call && !here.has_type => (false, true),
        "**" if !is_alone(leaves, at) && is_simple_power(leaves, at) => (false, true),
        "@" if at == 0 => (false, true),
        _ => (true, is_alone(leaves, at)),
    }
}

/// Whether both sides of `**` are names or numbers.
fn is_simple_power(leaves: &[Leaf], at: usize) -> bool {
    let is_name =
        |leaf: &Leaf| leaf.ends_value() && matches!(leaf.kind, Kind::Name | Kind::Keyword);
    let is_plain = |leaf: &Leaf| is_name(leaf) || leaf.kind == Kind::Number;
    if at == 0 || !is_plain(&leaves[at - 1]) {
        return false;
    }

    // `b` in `f(x).b` belongs to a call.
    let is_field = at >= 3 && is_name(&leaves[at - 1]) && leaves[at - 2].is(".");
    if is_field && leaves[at - 3].kind == Kind::Close {
        return false;
    }

    // On the right a sign may stand before it.
    let sign = usize::from(
        leaves.get(at + 1).is_some_and(|leaf| matches!(leaf.text.as_str(), "-" | "+" | "~")),
    );
    let right = &leaves[(at + 1 + sign).min(leaves.len())..];
    let end = right.iter().find(|leaf| !is_name(leaf) && !leaf.is("."));
    let is_call = end.is_some_and(|leaf| leaf.kind == Kind::Open && leaf.is_trailer);
    right.first().is_some_and(|leaf| leaf.kind == Kind::Number || is_name(leaf) && !is_call)
}

/// How well the line ends before a piece and behind it.
fn places(leaves: &[Leaf], at: usize, here: &Around) -> (u8, u8) {
    let (leaf, last) = (&leaves[at], before(leaves, at));
    let is_between = leaves[..at].iter().map(step).sum::<isize>() > 0;
    if here.lambdas > 0
        || here.is_target && !leaf.is(",")
        || matches!(leaf.kind, Kind::Open | Kind::Close)
    {
        return (0, 0);
    }
    if leaf.kind == Kind::Text {
        let is_joined = last.is_some_and(|last| last.kind == Kind::Text);
        return (if is_joined { 5 } else { 0 }, 0);
    }

    let is_after = |word: &str| last.is_some_and(|last| last.is(word));

    let before = match leaf.text.as_str() {
        "," => return (0, COMMA),
        "." if !leaves[0].is("from") && last.is_some_and(|last| last.kind == Kind::Close) => DOT,
        "fallback" if leaf.kind == Kind::Keyword => CHOICE,
        "and" | "or" => LOGIC,
        "is" => COMPARED,
        "in" if !is_after("not") => COMPARED,
        "not" if behind(leaves, at).is_some_and(|next| next.is("in")) => COMPARED,

        "for" if is_between => EACH,
        "if" if at > 0 && is_choice(leaves, at) => CHOICE,
        "if" if is_between => EACH,
        "else" if at > 0 => CHOICE,
        _ if leaf.kind == Kind::Mark && !is_alone(leaves, at) => {
            OPERATORS.iter().find(|(text, _)| leaf.is(text)).map_or(0, |(_, well)| *well)
        }
        _ => 0,
    };
    (before, 0)
}

/// 1 for a bracket that opens, and -1 for one that closes.
fn step(leaf: &Leaf) -> isize {
    match leaf.kind {
        Kind::Open => 1,
        Kind::Close => -1,
        _ => 0,
    }
}

/// Whether an `if` has an `else`, so that both choose a value.
fn is_choice(leaves: &[Leaf], at: usize) -> bool {
    let mut deep = 0;
    for leaf in &leaves[at + 1..] {
        deep += step(leaf);
        if deep < 0 {
            return false;
        }
        // Another `if` first means that this one asks about a `case`, or about the items of a `for`.
        if deep == 0 && ["else", "if", "for", ",", ":"].iter().any(|text| leaf.is(text)) {
            return leaf.is("else");
        }
    }
    false
}

/// Notes what a piece changes for those behind it.
fn pass(leaves: &[Leaf], at: usize, around: &mut Vec<Around>) {
    let leaf = &leaves[at];
    if leaf.kind == Kind::Open {
        let is_types =
            ["async", "def", "class", "struct", "trait"].iter().any(|word| leaves[0].is(word));
        let is_slice = leaf.is("[") && leaf.is_trailer && !(is_types && around.len() == 1);
        around.push(Around {
            is_call: leaf.is("(") && leaf.is_trailer,
            slice: is_slice.then(|| is_wide(leaves, at)),
            ..Around::default()
        });
        return;
    }

    let here = around.last_mut().expect("the line itself is always around");
    match leaf.text.as_str() {
        _ if leaf.kind == Kind::Text => {}
        "lambda" => here.lambdas += 1,
        ":" if here.lambdas > 0 => here.lambdas -= 1,
        ":" => here.has_type = true,
        "," if here.lambdas == 0 => here.has_type = false,
        "for" => here.is_target = true,
        "in" => here.is_target = false,
        _ => {}
    }
}

/// Whether what stands between two brackets has operators, calls or fields in it.
fn is_wide(leaves: &[Leaf], open: usize) -> bool {
    let end = leaves.iter().position(|leaf| leaf.id == leaves[open].partner).unwrap_or(open);
    let is_operator = |leaf: &Leaf| leaf.before > 0 && leaf.before != EACH;
    let is_word = |leaf: &Leaf| ["not", "lambda", "."].iter().any(|word| leaf.is(word));
    leaves[open + 1..end].iter().any(|leaf| is_operator(leaf) || is_word(leaf) || leaf.is_trailer)
}
