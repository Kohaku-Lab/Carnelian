//! Brackets that are only written when a line has to be split.

use crate::syntax::layout::pieces::reading::colon_of;
use crate::syntax::layout::pieces::roles::{CHOICE, COMMA};
use crate::syntax::layout::pieces::{Kind, Leaf, Line};

/// The marks that give something a value.
const GIVES: [&str; 13] =
    ["=", "+=", "-=", "*=", "/=", "//=", "%=", "**=", "|=", "&=", "^=", "<<=", ">>="];

/// The words and marks that a value stands behind.
const BEFORE: [&str; 13] = [
    "return", "assert", "while", "elif", "else", "if", "with", "case", "match", "from", ",", ":",
    "->",
];

/// Puts brackets that are not written around each value that a line may be split in. Those that are there and
/// say nothing are not written either.
pub fn with_optional(mut leaves: Vec<Leaf>) -> Vec<Leaf> {
    if let Some(at) = imported(&leaves) {
        take_names(&mut leaves, at);
        return leaves;
    }

    free_target(&mut leaves);

    // The inner ones first, so that the places of the outer ones only have to move.
    let mut all = values(&leaves);
    all.extend(choices(&leaves));
    all.extend(singles(&leaves));
    all.retain(|(start, end)| start < end);
    all.sort_by_key(|(start, end)| (usize::MAX - start, *end));
    all.dedup();

    for at in 0..all.len() {
        let (start, end) = all[at];
        let before = leaves.len();
        wrap(&mut leaves, start, end);
        for (_, last) in all[at + 1..].iter_mut().filter(|(_, last)| *last >= end) {
            *last = *last + leaves.len() - before;
        }
    }
    leaves
}

/// Where each `a if b else c` begins and ends that has no brackets around it.
fn choices(leaves: &[Leaf]) -> Vec<(usize, usize)> {
    let ifs = (1..leaves.len()).filter(|at| leaves[*at].is("if") && leaves[*at].before == CHOICE);
    let around = ifs.map(|at| {
        let start = start_of(leaves, at);
        (start, end_of(leaves, at))
    });
    let has_brackets = |start: usize, end: usize| {
        let is_open = start > 0 && leaves[start - 1].is("(");
        is_open && leaves.get(end).is_some_and(|leaf| leaf.is(")"))
    };
    around.filter(|(start, end)| !has_brackets(*start, *end)).collect()
}

/// Where the value begins that an `if` stands in.
fn start_of(leaves: &[Leaf], at: usize) -> usize {
    let mut deep = 0;
    let before = (0..at).rev().find(|at| {
        let leaf = &leaves[*at];
        match leaf.kind {
            Kind::Close => deep += 1,
            Kind::Open if deep == 0 => return true,
            Kind::Open => deep -= 1,
            _ => {}
        }

        // The `in` of a `for` stands before a value, and one that compares in it. So it is with `raise`.
        let is_each = leaf.is("in") && leaf.before == 0 && !leaves[at - 1].is("not");
        let is_raise = leaf.is("raise") && *at == 0;
        let is_end = is_each || is_raise || BEFORE.iter().any(|text| leaf.is(text));
        deep == 0 && (is_end || GIVES.iter().any(|mark| leaf.is(mark)))
    });
    before.map_or(0, |before| before + 1)
}

/// Where it ends. The `if` and the `else` of others in it belong to it.
fn end_of(leaves: &[Leaf], at: usize) -> usize {
    let mut deep = 0;
    let (mut open, mut lambdas) = (1, 0);
    let end = leaves[at + 1..].iter().position(|leaf| {
        match leaf.kind {
            Kind::Open => deep += 1,
            Kind::Close if deep == 0 => return true,
            Kind::Close => deep -= 1,
            _ => {}
        }
        if deep > 0 {
            return false;
        }

        if leaf.is("lambda") {
            lambdas += 1;
        } else if leaf.is(":") && lambdas > 0 {
            lambdas -= 1;
            return false;
        } else if leaf.is("if") && leaf.before == CHOICE {
            open += 1;
        } else if leaf.is("else") {
            open -= 1;
        }

        lambdas == 0
            && ["for", ",", ":", "if", "from"].iter().any(|text| leaf.is(text))
            && open == 0
    });
    end.map_or(leaves.len(), |end| at + 1 + end)
}

/// Where the brackets stand that are all there is in a list or a set.
fn singles(leaves: &[Leaf]) -> Vec<(usize, usize)> {
    let place = |id: usize| leaves.iter().position(|leaf| leaf.id == id);
    let is_list = |leaf: &Leaf| leaf.is("[") && !leaf.is_trailer || leaf.is("{");
    let opens = (1..leaves.len()).filter(|at| leaves[*at].is("(") && is_list(&leaves[at - 1]));
    let around = opens.filter_map(|at| Some((at, place(leaves[at].partner)? + 1)));
    around
        .filter(|(at, end)| leaves.get(*end).is_some_and(|leaf| leaf.id == leaves[at - 1].partner))
        .collect()
}

/// The place of the first name behind `import`, or of the bracket before it.
fn imported(leaves: &[Leaf]) -> Option<usize> {
    let at = leaves.iter().position(|leaf| leaf.is("import"))?;
    leaves[0].is("from").then_some(at + 1)
}

/// Puts such brackets around the names of an import, or does not write those that are there.
fn take_names(leaves: &mut Vec<Leaf>, start: usize) {
    let end = leaves.len();
    if !leaves[start].is("(") {
        return wrap(leaves, start, end);
    }
    leaves[start].text.clear();
    leaves[end - 1].text.clear();
}

/// Does not write the brackets around all names that a `for` gives, or that stand before a `=`.
fn free_target(leaves: &mut [Leaf]) {
    let (start, behind) = if leaves[0].is("for") { (1, "in") } else { (0, "=") };
    if !leaves.get(start).is_some_and(|leaf| leaf.is("(")) {
        return;
    }

    let close = leaves.iter().position(|leaf| leaf.id == leaves[start].partner);
    let is_all = |at: &usize| leaves.get(at + 1).is_some_and(|leaf| leaf.is(behind));
    let has_notes = |at: &usize| {
        leaves[start..=*at].iter().any(|leaf| !leaf.notes.is_empty() || leaf.kind == Kind::Comment)
    };

    // A single name with a comma would look like a slip without them.
    let is_plain = |at: &usize| start == 1 || !leaves[at - 1].is(",");
    if let Some(close) = close.filter(|at| is_all(at) && !has_notes(at) && is_plain(at)) {
        leaves[start].text.clear();
        leaves[close].text.clear();
    }
}

/// Where the values of a line begin and end.
fn values(leaves: &[Leaf]) -> Vec<(usize, usize)> {
    let end = leaves.len();
    let colon = colon_of(leaves).unwrap_or(end);
    let outside = outside(leaves);
    let first_of = |word: &str| outside.iter().copied().find(|at| leaves[*at].is(word));

    match leaves[0].text.as_str() {
        _ if leaves[0].kind == Kind::Text => Vec::new(),
        "if" | "elif" | "while" => vec![(1, colon)],
        "del" => vec![(1, end)],
        // The errors that it takes, without the name.
        "except" => vec![(1, first_of("as").unwrap_or(colon).min(colon))],
        "for" => first_of("in").map_or(Vec::new(), |at| vec![(1, at), (at + 1, colon)]),
        "assert" => match first_of(",") {
            Some(at) => vec![(1, at), (at + 1, end)],
            None => vec![(1, end)],
        },

        "case" => {
            let guard = first_of("if").filter(|at| *at < colon);
            let guard_value = guard.map(|at| (at + 1, colon));
            let first = [(1, guard.unwrap_or(colon))];
            first.into_iter().chain(guard_value).chain([(colon + 1, end)]).collect()
        }
        "return" if !leaves.get(1).is_some_and(|leaf| leaf.is("match")) => vec![(1, end)],

        // Brackets around what a function gives would make it a function itself.
        "async" | "def" | "class" | "struct" | "enum" | "trait" | "implement" | "type" | "from"
        | "with" | "return" => Vec::new(),

        // What stands behind each `=`.
        _ => {
            let is_give = |at: &usize| GIVES.iter().any(|mark| leaves[*at].is(mark));
            let gives: Vec<usize> = outside.iter().copied().filter(is_give).collect();
            let ends = gives.iter().copied().skip(1).chain([end]);
            let values = gives.iter().zip(ends).map(|(at, end)| (at + 1, end));
            let is_match = |at: usize| leaves.get(at).is_some_and(|leaf| leaf.is("match"));
            let values = values.filter(|(at, _)| !is_match(*at));

            // Several things on the left get theirs from one value.
            let first = gives
                .first()
                .copied()
                .filter(|end| outside.iter().any(|at| at < end && leaves[*at].is(",")));
            first.map(|end| (0, end)).into_iter().chain(values).collect()
        }
    }
}

/// The places of a line that are not between brackets, nor in a `lambda`.
fn outside(leaves: &[Leaf]) -> Vec<usize> {
    let (mut deep, mut found) = (0, Vec::new());
    let mut is_lambda = false;

    for (at, leaf) in leaves.iter().enumerate() {
        match leaf.kind {
            Kind::Open => deep += 1,
            Kind::Close => deep -= 1,
            _ if deep > 0 => {}
            _ if leaf.is("lambda") => is_lambda = true,
            _ if is_lambda => is_lambda = !leaf.is(":"),
            _ => found.push(at),
        }
    }
    found
}

/// Puts brackets around the pieces from `start` to `end`.
fn wrap(leaves: &mut Vec<Leaf>, start: usize, end: usize) {
    // Those that are there already.
    let is_around = |leaves: &[Leaf], start: usize, end: usize| {
        leaves[start].kind == Kind::Open
            && ["(", ""].contains(&leaves[start].text.as_str())
            && leaves[start].partner == leaves[end - 1].id
    };

    if leaves[start].text.is_empty() && is_around(leaves, start, end) {
        return;
    }
    if is_around(leaves, start, end) {
        let is_named = leaves.get(start + 2).is_some_and(|leaf| leaf.is(":="));
        let is_asked =
            ["if", "elif", "while"].iter().any(|word| start > 0 && leaves[start - 1].is(word));
        if is_named && !is_asked || !is_needless(&leaves[start..end]) {
            return;
        }

        let mut last = end - 1;
        while is_around(leaves, start + 1, last) && is_needless(&leaves[start + 1..last]) {
            leaves.remove(last - 1);
            leaves.remove(start + 1);
            last -= 2;
        }
        leaves[start].text.clear();
        leaves[last].text.clear();
        return;
    }

    if end - start == 1 && leaves[start].text.contains('\n') {
        return;
    }
    let id = leaves.iter().map(|leaf| leaf.id).max().unwrap_or(0) + 1;
    let mut open = Leaf { partner: id + 1, ..Leaf::new(id, Kind::Open, "") };
    let mut close = Leaf { partner: id, ..Leaf::new(id + 1, Kind::Close, "") };

    // The space before the value stands before the bracket, and what is said behind more than one piece behind it.
    open.has_space = std::mem::take(&mut leaves[start].has_space);
    if end - start > 1 {
        close.notes = std::mem::take(&mut leaves[end - 1].notes);
    }
    leaves.insert(end, close);
    leaves.insert(start, open);
}

/// Whether a pair of brackets is there for the reader alone.
fn is_needless(pair: &[Leaf]) -> bool {
    let inside = Line { leaves: pair[1..pair.len() - 1].to_vec(), ..Line::default() };
    let has_notes = pair[..pair.len() - 1].iter().any(|leaf| !leaf.notes.is_empty());
    let is_one = inside.breaks().iter().all(|well| *well < COMMA);
    !inside.leaves.is_empty() && is_one && !has_notes && !inside.has_comment()
}
