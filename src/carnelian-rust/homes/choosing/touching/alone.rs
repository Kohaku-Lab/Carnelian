//! New things that nobody else has had yet, so that a change of one is seen through its own name alone.

use crate::contracts::Use;
use crate::homes::choosing::graph::Graph;
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::steps::Body;

/// For each line, which slots may have something then that somebody else has, too. `behind` says which are
/// used behind each line, and `captured` which a function in this one keeps.
pub fn known(
    body: &Body,
    graph: &Graph,
    uses: &[Uses],

    (behind, captured): (&[Vec<bool>], &[bool]),
) -> Vec<Vec<bool>> {
    let always: Vec<bool> = (0..body.slots.len())
        .map(|slot| body.slots[slot].given.is_some() || captured[slot])
        .collect();
    let mut known = vec![always.clone(); graph.lines.len()];
    let mut open: Vec<usize> = (0..graph.lines.len()).collect();

    while let Some(at) = open.pop() {
        let mut now = known[at].clone();
        for (slot, want) in &uses[at].wants {
            now[*slot] |= !matches!(want, Want::Use(Use::Look | Use::Change));
        }
        for (slot, from) in &uses[at].fills {
            now[*slot] = always[*slot] || !is_alone(from, &known[at], &behind[at]);
        }

        for &next in &graph.next[at] {
            let is_new = known[next].iter().zip(&now).any(|(before, now)| *now && !*before);
            if is_new {
                known[next].iter_mut().zip(&now).for_each(|(before, now)| *before |= *now);
                open.push(next);
            }
        }
    }
    known
}

/// Whether what comes from there is something that nobody else has: it is new, or it was in a slot alone that
/// nobody uses any more.
fn is_alone(from: &From, known: &[bool], behind: &[bool]) -> bool {
    match from {
        From::New => true,
        From::Same(other) => !known[*other] && !behind[*other],
        _ => false,
    }
}
