//! What a program writes for something that stands inside of something else.

use crate::source::Span;
use crate::steps::{param_of, Body, Does, Line, Link, Make, Slot, Step};

/// How the program writes what is in a slot, such as `team[0]`, and where that stands. A slot with a name of
/// its own is called by it.
pub fn said(body: &Body, slot: Slot) -> Option<(String, Option<Span>)> {
    if let Some(name) = &body.slots[slot].name {
        return Some((name.clone(), None));
    }

    let line = fills(&body.lines, slot)?;
    let text = match &line.step {
        Step::Name { place, .. } => {
            let (root, _) = said(body, place.root)?;
            place.path.iter().map(|link| written(body, link)).fold(root, |all, one| all + &one)
        }
        Step::Call { does: Does::Holds, args, .. } => said(body, args[0])?.0,
        Step::Make { what: Make::Int(number), .. } => number.to_string(),
        Step::Make { what: Make::Text(text), .. } => format!("{text:?}"),
        _ => return None,
    };
    Some((text, Some(line.span)))
}

/// One step on the way to a place.
pub fn written(body: &Body, link: &Link) -> String {
    let inside = |slot: &Slot| said(body, *slot).map_or_else(|| "...".to_owned(), |(text, _)| text);
    match link {
        Link::Item(at) => format!("[{}]", inside(at)),
        Link::Key(key) => format!("[{}]", inside(key)),
        Link::Field(name) => format!(".{name}"),
        Link::Part(at) => format!("[{at}]"),
        _ => String::new(),
    }
}

/// The collection that the slot names an item of, where the operation shows it.
pub fn collection(body: &Body, slot: Slot) -> Option<Slot> {
    let Step::Name { place, .. } = &fills(&body.lines, slot)?.step else { return None };
    matches!(place.path.as_slice(), [Link::Key(_) | Link::Item(_)]).then_some(place.root)
}

/// The parameter that a slot is, also where the function has it to name what stands in it.
pub fn param(body: &Body, slot: Slot) -> Option<Slot> {
    param_of(&body.slots, slot).or_else(|| match &fills(&body.lines, slot)?.step {
        Step::Call { does: Does::Holds, args, .. } => param(body, args[0]),
        _ => None,
    })
}

/// The line that first gives a slot its value.
fn fills(lines: &[Line], slot: Slot) -> Option<&Line> {
    lines.iter().find_map(|line| match &line.step {
        Step::Name { into, .. } | Step::Make { into, .. } if *into == slot => Some(line),
        Step::Call { into: Some(into), .. } if *into == slot => Some(line),
        step => step.below().into_iter().find_map(|below| fills(below, slot)),
    })
}
