//! What a copy has in common with itself, and with what it was made of.

use std::cell::RefCell;
use std::rc::Rc;

use crate::apart::{Apart, Copies};
use crate::Shared;

/// Something with a way to others of its kind, and a way through a list.
#[derive(Clone)]
struct Node {
    value: i64,
    next: Option<Shared<Node>>,
    near: Shared<Vec<Shared<Node>>>,
}

impl Apart for Node {
    const GOES_ROUND: bool = true;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        Self {
            value: self.value,
            next: self.next.apart_in(copies),
            near: self.near.apart_in(copies),
        }
    }

    fn begin(&self, copies: &mut Copies) -> Self {
        Self { value: self.value, next: self.next.begin(copies), near: self.near.begin(copies) }
    }

    fn finish(&self, copies: &mut Copies) -> impl FnOnce(&mut Self) {
        let next = self.next.apart_in(copies);
        let near = self.near.apart_in(copies);
        move |copy| {
            copy.next = next;
            copy.near = near;
        }
    }
}

/// A node that nobody else has.
fn node(value: i64, next: Option<Shared<Node>>) -> Shared<Node> {
    Rc::new(RefCell::new(Node { value, next, near: Shared::default() }))
}

#[test]
fn one_object_in_two_places_is_one_in_the_copy() {
    let one = Rc::new(RefCell::new("a".to_owned()));
    let copy = Copies::of_all(&[one.clone(), one.clone()]);
    assert!(Rc::ptr_eq(&copy[0], &copy[1]) && !Rc::ptr_eq(&copy[0], &one));

    let pair = (Some(one.clone()), vec![one.clone()]).apart();
    assert!(pair.0.is_some_and(|first| Rc::ptr_eq(&first, &pair.1[0])));

    let two = Copies::of_all(&[one.clone(), Rc::new(RefCell::new("a".to_owned()))]);
    assert!(!Rc::ptr_eq(&two[0], &two[1]));
}

#[test]
fn what_is_in_itself_is_so_in_the_copy() {
    let one = node(1, None);
    one.borrow_mut().next = Some(one.clone());
    one.borrow().near.borrow_mut().push(one.clone());

    for copy in [one.apart(), Copies::behind(&*one.borrow())] {
        assert!(!Rc::ptr_eq(&copy, &one));
        assert!(copy.borrow().next.as_ref().is_some_and(|next| Rc::ptr_eq(next, &copy)));
        assert!(Rc::ptr_eq(&copy.borrow().near.borrow()[0], &copy));
        copy.borrow_mut().next = None;
        copy.borrow().near.borrow_mut().clear();
    }
    one.borrow_mut().next = None;
    one.borrow().near.borrow_mut().clear();
}

#[test]
fn a_copy_that_begins_in_the_middle_of_a_round_leads_back_to_its_beginning() {
    let one = node(1, None);
    one.borrow_mut().next = Some(node(2, Some(one.clone())));

    let copy = one.borrow().next.apart();
    let back = copy.as_ref().and_then(|two| two.borrow().next.clone());
    let again = back.as_ref().and_then(|one| one.borrow().next.clone());
    assert!(copy.is_some_and(|two| again.is_some_and(|again| Rc::ptr_eq(&two, &again))));

    back.into_iter().chain([one]).for_each(|one| one.borrow_mut().next = None);
}

#[test]
fn a_list_that_holds_what_has_it_leads_back_to_its_copy() {
    let one = node(1, None);
    let list = one.borrow().near.clone();
    list.borrow_mut().push(one.clone());

    let copy: Shared<Vec<Shared<Node>>> = Copies::behind(&*list.borrow());
    let first = copy.borrow()[0].clone();
    assert!(Rc::ptr_eq(&first.borrow().near, &copy) && !Rc::ptr_eq(&copy, &list));
    copy.borrow_mut().clear();
    list.borrow_mut().clear();
}

/// Something that is found by all that is in it.
impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.next == other.next
    }
}

impl Eq for Node {}

/// A key that looks into an object to say where it goes.
#[derive(Clone, PartialEq, Eq)]
struct Key(Shared<Node>);

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let next = self.0.borrow().next.as_ref().map(|next| next.borrow().value);
        (self.0.borrow().value, next).hash(state);
    }
}

impl Apart for Key {
    const GOES_ROUND: bool = true;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        Self(self.0.apart_in(copies))
    }
}

#[test]
fn a_key_is_whole_before_it_is_asked_where_it_goes() {
    let key = Key(node(1, Some(node(2, None))));
    let set = Rc::new(RefCell::new(crate::Set::from_iter([key.clone()])));
    let dict = crate::Dict::from_iter([(key.clone(), 5_i64)]);

    let (first, sets, dict) = (key.clone(), vec![set.clone(), set], dict).apart();
    assert!(sets[0].borrow().contains(&first) && dict.contains_key(&first));
    assert!(sets[0].borrow().contains(&key) && dict.contains_key(&key));
    assert!(Rc::ptr_eq(&sets[0], &sets[1]));
    assert!(sets[0].borrow().iter().all(|one| Rc::ptr_eq(&one.0, &first.0)));
}

/// A key that says by the number of keys in it where it goes.
#[derive(Clone)]
struct Full(Shared<crate::Set<Full>>, i64);

impl PartialEq for Full {
    fn eq(&self, other: &Self) -> bool {
        self.1 == other.1
    }
}

impl Eq for Full {}

impl std::hash::Hash for Full {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.1, self.0.borrow().is_empty()).hash(state);
    }
}

impl Apart for Full {
    const GOES_ROUND: bool = true;

    fn apart_in(&self, copies: &mut Copies) -> Self {
        Self(self.0.apart_in(copies), self.1)
    }
}

#[should_panic(expected = "already mutably borrowed")]
#[test]
fn a_key_that_looks_into_what_is_not_whole_stops() {
    let [one, two] = [1, 2].map(|name| Full(Shared::default(), name));
    for (key, name) in [(&one, 3), (&two, 4)] {
        key.0.borrow_mut().insert(Full(Shared::default(), name));
    }
    one.0.borrow_mut().insert(two.clone());
    two.0.borrow_mut().insert(one.clone());
    one.apart();
}

#[test]
fn a_long_chain_needs_no_deep_stack() {
    let mut chain = node(0, None);
    for value in 1..200_000 {
        chain = node(value, Some(chain));
    }

    // Both go away link by link, because the test has no `Drop` for them.
    let mut count = 0;
    for start in [chain.apart(), chain] {
        let mut next = Some(start);
        while let Some(one) = next {
            next = one.borrow_mut().next.take();
            count += 1;
        }
    }
    assert_eq!(count, 400_000);
}
