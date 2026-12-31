//! A dog that is seen as an animal is the same dog.

use std::cell::{BorrowError, BorrowMutError, Ref, RefCell, RefMut};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use super::{Handle, Within};
use crate::own::parts::Trail;
use crate::own::{moving, At, Changing, Field, Looking, Root};

/// The class above.
struct Animal {
    hp: i64,
}

/// A class below it, with a part that can have names.
struct Dog {
    base: Animal,
    fleas: Vec<i64>,
}

/// Says how the cell `$cell` of a dog has an animal in it.
macro_rules! dog_is_an_animal {
    ($cell:ty) => {
        impl Within<Animal> for $cell {
            fn look(&self) -> Result<Ref<'_, Animal>, BorrowError> {
                Within::<Dog>::look(self).map(|dog| Ref::map(dog, |dog| &dog.base))
            }

            fn change(&self) -> Result<RefMut<'_, Animal>, BorrowMutError> {
                Within::<Dog>::change(self).map(|dog| RefMut::map(dog, |dog| &mut dog.base))
            }

            fn way(&self) -> Option<Trail<'_>> {
                Within::<Dog>::way(self)
            }
        }
    };
}
dog_is_an_animal!(RefCell<Dog>);
dog_is_an_animal!(Root<Dog>);

/// The way to an object by its handle, as the handles that a program has give it.
struct Seen<H>(H);

impl<H: Handle<dyn Within<Animal>>> At<Animal> for Seen<H> {
    fn borrow(&self) -> Looking<'_, Animal> {
        self.0.looking()
    }

    fn borrow_mut(&self) -> Changing<'_, Animal> {
        self.0.changing()
    }

    fn trail(&self) -> Option<Trail<'_>> {
        self.0.way()
    }
}

/// A dog with two fleas.
fn dog() -> Dog {
    Dog { base: Animal { hp: 3 }, fleas: vec![1, 2] }
}

/// Whether this stops with a message.
fn stops(run: impl FnOnce()) -> bool {
    catch_unwind(AssertUnwindSafe(run)).is_err()
}

/// What holds for every pointer to a dog of which only the animal is known.
fn is_the_same<H: Handle<dyn Within<Animal>>>(dog: Rc<impl Within<Dog> + Within<Animal>>) {
    let hp = |dog: &dyn Within<Dog>| dog.look().unwrap().base.hp;
    let counted: Rc<dyn Within<Animal>> = dog.clone();
    let one = H::wrap(counted);
    let other = one.clone();

    one.changing::<Animal>().hp += 4;
    assert_eq!((hp(&*dog), other.looking::<Animal>().hp), (7, 7));
    assert_eq!(one.place(), other.place());
    assert_eq!(one.place(), Rc::as_ptr(&dog).cast());

    // A borrow of the part is one of the whole.
    let looking = one.looking::<Animal>();
    assert!(Within::<Dog>::change(&*dog).is_err() && Within::<Dog>::look(&*dog).is_ok());
    assert!(stops(|| drop(other.changing::<Animal>())));
    drop(looking);
    let changing = Within::<Dog>::change(&*dog).unwrap();
    assert!(stops(|| drop(other.looking::<Animal>())));
    drop(changing);

    drop((one, other));
    assert_eq!(Rc::strong_count(&dog), 1);
}

/// A name for a part that only the dog has is known to who comes by way of the animal.
fn knows_the_names<H: Handle<dyn Within<Animal>>>() {
    let dog = Root::new(dog());
    let animal = Seen(H::wrap(dog.clone()));
    let look: fn(&Dog) -> &Vec<i64> = |dog| &dog.fleas;
    let fleas = Field::new(dog.clone(), "fleas", look, |dog| &mut dog.fleas);

    assert!(stops(|| drop(moving::anything(&animal, "line 4"))));
    assert_eq!(*fleas.borrow(), [1, 2]);
    drop(fleas);
    moving::anything(&animal, "line 4").hp = 0;
    assert_eq!(dog.borrow().base.hp, 0);
}

#[test]
fn a_pointer_of_one_thread_leads_to_the_whole_object() {
    is_the_same::<Rc<dyn Within<Animal>>>(Rc::new(RefCell::new(dog())));
    is_the_same::<Rc<dyn Within<Animal>>>(Root::new(dog()));
    knows_the_names::<Rc<dyn Within<Animal>>>();
}

#[cfg(feature = "python")]
mod python {
    //! The same with pointers that Python has, too.

    use std::sync::Once;

    use pyo3::Python;

    use super::*;
    use crate::shared::python::{own, Pointer};

    /// Runs a test on a thread that is attached to Python.
    fn attached<R>(test: impl FnOnce() -> R) -> R {
        static START: Once = Once::new();
        START.call_once(Python::initialize);
        Python::attach(|py| {
            own(py).unwrap();
            test()
        })
    }

    /// A pointer for all threads of Python.
    type Known = Pointer<dyn Within<Animal>>;

    #[test]
    fn a_pointer_of_python_leads_to_the_whole_object() {
        attached(|| {
            is_the_same::<Known>(Rc::new(RefCell::new(dog())));
            is_the_same::<Known>(Root::new(dog()));
            knows_the_names::<Known>();
        });
    }

    #[test]
    fn a_detached_thread_can_do_nothing_with_it() {
        let one = attached(|| Known::wrap(Rc::new(RefCell::new(dog()))));
        assert!(stops(|| drop(one.counted())));
        assert!(stops(|| drop(one.looking::<Animal>())));
        assert!(stops(|| drop(one.changing::<Animal>())));
        attached(|| assert_eq!(one.looking::<Animal>().hp, 3));
        attached(move || drop(one));
    }
}
