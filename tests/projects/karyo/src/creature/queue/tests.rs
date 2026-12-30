//! The queue alone.

#[cfg(steps)]
use super::waiting::{QueueRef as Queue, QueuedEventRef as QueuedEvent};
use super::JoinLimits;
#[cfg(not(steps))]
use super::{Queue, QueuedEvent};
use crate::creature::vocab::{EventKind, When};

/// A queue with one event for each word: `who.when`, numbered from 1.
fn queue(events: &str) -> Queue {
    #[cfg(steps)]
    let queue = Queue::default();
    #[cfg(not(steps))]
    let mut queue = Queue::default();
    for (at, one) in events.split_whitespace().enumerate() {
        let (sender, when) = one.split_once('.').unwrap_or((one, "soon"));
        let when = match when {
            "alone" => When::OwnTurn,
            "later" => When::NoWake,
            "first" => When::First,
            _ => When::Shared,
        };
        let kind = match sender {
            "startup" => EventKind::Startup,
            "drive" => EventKind::Drive,
            "timer" => EventKind::Other,
            _ => EventKind::Person,
        };
        #[cfg(steps)]
        queue.put(&QueuedEvent::new(at as u64 + 1, kind, &Some(sender.into()), when));
        #[cfg(not(steps))]
        queue.put(QueuedEvent::new(at as u64 + 1, kind, Some(sender.into()), when));
    }
    queue
}

fn nos(events: Vec<QueuedEvent>) -> Vec<u64> {
    #[cfg(steps)]
    let numbers = events.iter().map(|one| one.borrow().no);
    #[cfg(not(steps))]
    let numbers = events.iter().map(|one| one.no);
    numbers.collect()
}

/// The turns that open one after the other, each with what it takes.
fn turns(queue: Queue) -> Vec<Vec<u64>> {
    #[cfg(not(steps))]
    let mut queue = queue;
    std::iter::from_fn(|| Some(nos(queue.claim())).filter(|turn| !turn.is_empty())).collect()
}

#[test]
fn a_turn_takes_what_may_share_it() {
    let cases: &[(&str, &[&[u64]])] = &[
        ("ann ben ann", &[&[1, 2, 3]]),
        // One that keeps its turn holds back what its sender says after it, and nobody else.
        ("ann ben.alone ben cid", &[&[1, 4], &[2], &[3]]),
        ("ann.alone ann", &[&[1], &[2]]),
        ("startup ann", &[&[1], &[2]]),
        // What waits for company opens no turn, and goes along with the next.
        ("timer.later", &[]),
        ("timer.later ann", &[&[1, 2]]),
        ("ann timer.later ben.alone", &[&[1, 2], &[3]]),
        ("ann ben.first", &[&[2], &[1]]),
    ];
    for (events, expected) in cases {
        assert_eq!(turns(queue(events)), *expected, "{events}");
    }
}

#[test]
fn a_running_turn_takes_only_what_the_limits_allow() {
    let cases: &[(&str, JoinLimits, &[u64])] = &[
        ("ann ben", JoinLimits::default(), &[1, 2]),
        ("ann ben cid", JoinLimits { before: Some(2), ..JoinLimits::default() }, &[1, 2]),
        // What is older than the first message of the turn waits, with all its sender says.
        ("ann ben ann", JoinLimits { after: 2, ..JoinLimits::default() }, &[2]),
        ("timer.later", JoinLimits { not_only_aside: true, ..JoinLimits::default() }, &[]),
        ("timer.later", JoinLimits::default(), &[1]),
    ];
    for (events, limits, expected) in cases {
        #[cfg(steps)]
        let claimed = queue(events).claim_more(&(*limits).into());
        #[cfg(not(steps))]
        let claimed = queue(events).claim_more(*limits);
        assert_eq!(nos(claimed), *expected, "{events} {limits:?}");
    }
}

#[test]
fn the_order_can_be_changed_while_events_wait() {
    let line = queue("ann ben timer.later cid");
    #[cfg(not(steps))]
    let mut line = line;
    assert!(line.open_next_with(4));
    assert!(!line.open_next_with(3), "what waits for company is not in the line");
    line.wake_for(&[3]);
    #[cfg(steps)]
    let copy = carnelian_std::Apart::apart(&line);
    #[cfg(not(steps))]
    let copy = line.clone();
    assert_eq!(turns(copy), [vec![4], vec![1, 2, 3]]);
    line.dont_wake_for(&[1, 2, 3]);
    let first = line.claim();
    assert_eq!(nos(first.clone()), [4]);
    assert!(line.is_empty() && line.claim().is_empty());
    line.put_back(first);
    #[cfg(steps)]
    let gone = {
        let person: std::rc::Rc<dyn Fn(&QueuedEvent) -> bool> =
            std::rc::Rc::new(|one| one.borrow().kind == EventKind::Person);
        line.remove(&person)
    };
    #[cfg(not(steps))]
    let gone = line.remove(|one| one.kind == EventKind::Person);
    assert_eq!(nos(gone), [1, 2, 4]);
}
