//! What a pointer does because its value can, and that it is the same as for one thread.

use std::cell::RefCell;
use std::rc::Rc;

use super::{attached, stops};
use crate::shared::plain::{self, HandleExt as _};
use crate::shared::python::{shared, HandleExt, Shared};
use crate::{Apart, JsonWriter, ToJson};

/// The JSON of a value.
fn json(value: &impl ToJson) -> String {
    JsonWriter::encode(value, None, |number| number.to_string())
}

#[test]
fn it_compares_and_shows_the_value() {
    attached(|_| {
        let (one, same, more) = (shared(vec![1]), shared(vec![1]), shared(vec![2]));
        assert!(one == same && one < more && one.cmp(&same).is_eq());
        assert_eq!(Shared::<Vec<i64>>::default(), shared(Vec::new()));

        let plain = Rc::new(RefCell::new(vec![1]));
        assert_eq!(format!("{one:?}"), format!("{plain:?}"));
        let (_changing, _too) = (one.borrow_mut(), plain.borrow_mut());
        assert_eq!(format!("{one:?}"), format!("{plain:?}"));
    });
}

#[test]
fn a_copy_apart_has_nothing_in_common() {
    attached(|_| {
        let one = shared(vec![shared(1)]);
        let copy = one.apart();
        *copy.borrow()[0].borrow_mut() += 1;
        assert_eq!((*one.borrow()[0].borrow(), *copy.borrow()[0].borrow()), (1, 2));
    });
}

#[test]
fn a_value_that_somebody_else_has_is_copied_out() {
    attached(|_| {
        let one = shared(vec![1]);
        let second = one.clone();
        assert_eq!((one.into_inside(), second.count()), (vec![1], 1));
        assert_eq!(second.into_inside(), [1]);

        let one = plain::shared(vec![1]);
        let second = one.clone();
        assert_eq!((one.into_inside(), plain::HandleExt::count(&second)), (vec![1], 1));
    });
}

#[test]
fn json_has_a_shared_value_twice_but_never_inside_itself() {
    /// Something that can have itself.
    struct Node(Vec<Shared<Node>>);
    impl ToJson for Node {
        fn to_json(&self, out: &mut JsonWriter) {
            self.0.to_json(out);
        }
    }

    attached(|_| {
        let inner = shared(vec![1i64]);
        assert_eq!(json(&shared(vec![inner.clone(), inner])), "[[1],[1]]");

        let node = shared(Node(Vec::new()));
        let itself = node.clone();
        node.borrow_mut().0.push(itself);
        assert!(stops("inside itself", || drop(json(&node))));
        node.borrow_mut().0.clear();
    });
}

#[cfg(feature = "own")]
#[test]
fn a_thing_leaves_its_pointer_only_alone() {
    use crate::own::Given;

    attached(|_| {
        assert_eq!(shared(1).given("line 1"), 1);
        let one = shared(1);
        let _second = one.clone();
        assert!(stops("line 2: somebody else", || assert_eq!(one.given("line 2"), 1)));
    });
}

#[cfg(feature = "serde")]
#[test]
fn serde_reads_and_writes_the_value() {
    use serde::de::value::{Error, I64Deserializer};
    use serde::de::IntoDeserializer;
    use serde::{Deserialize, Serialize};

    /// Shows what a value is written as, in the format of `serde` itself.
    struct Written<'a>(&'a Shared<i64>);
    impl std::fmt::Display for Written<'_> {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.serialize(out)
        }
    }

    attached(|_| {
        let from: I64Deserializer<Error> = 7i64.into_deserializer();
        let one = Shared::<i64>::deserialize(from).unwrap();
        assert_eq!(Written(&one).to_string(), "7");

        let _changing = one.borrow_mut();
        assert!(stops("Display", || drop(Written(&one).to_string())));
    });
}
