//! The objects that a copy has so far.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::apart::Apart;

/// A pointer to an object that several names may hold.
pub trait Pointer: Clone + 'static {
    /// What the object holds.
    type Inside: Apart;

    /// A new object.
    fn begun(inside: Self::Inside) -> Self;

    /// How many names hold the object.
    fn names(&self) -> usize;

    /// Looks at what the object holds.
    fn look<R>(&self, with: impl FnOnce(&Self::Inside) -> R) -> R;

    /// Changes what the object holds.
    fn change(&self, with: impl FnOnce(&mut Self::Inside));
}

/// Where something stands, and what it is. The first thing in an object stands where the object does.
type Key = (*const (), TypeId);

/// Something that a copy still needs.
type Rest = Box<dyn FnOnce(&mut Copies)>;

/// How many objects may be begun inside of one another. All behind them come later.
const DEEP: usize = 64;

/// How many starts are looked through one by one.
const FEW: usize = 4;

/// Mixes the few numbers of a [`Key`].
#[derive(Default)]
struct Places(u64);

impl Hasher for Places {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut whole = [0; 8];
            whole[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_ne_bytes(whole));
        }
    }

    fn write_u64(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(23) ^ number).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write_usize(&mut self, number: usize) {
        self.write_u64(number as u64);
    }
}

/// The copies of one `clone`: those of objects that may come again, and what these still need.
#[derive(Default)]
pub struct Copies {
    known: HashMap<Key, Box<dyn Any>, BuildHasherDefault<Places>>,
    rest: Vec<Rest>,
    deep: usize,
    /// Whether nothing is copied yet that has a pointer around it. A way back leads to the very pointers
    /// that the copy began with, so the number of names says nothing about them.
    is_outside: bool,
    /// Where the objects with a single name are that the copy began with. Only a way back leads there.
    starts: Vec<*const ()>,
}

impl Copies {
    /// Copies of all items, which have in common what the items have in common.
    pub fn of_all<T: Apart>(items: &[T]) -> Vec<T> {
        Self::whole(|copies| {
            // Nothing leads back to the place of an item. Where it may, the list has a pointer.
            copies.is_outside = false;
            items.iter().map(|one| one.apart_in(copies)).collect()
        })
    }

    /// A pointer to a copy of what somebody looks at. What leads back to that leads back to the copy.
    pub fn behind<P: Pointer>(inside: &P::Inside) -> P {
        Self::whole(|copies| copies.root(inside))
    }

    /// Runs `copy`, and then finishes everything that it began.
    pub(super) fn whole<T>(copy: impl FnOnce(&mut Self) -> T) -> T {
        let mut copies = Self { is_outside: true, ..Self::default() };
        let made = copy(&mut copies);
        copies.is_outside = false;
        copies.finish();
        made
    }

    /// Finishes everything that is begun, so that others can look into it.
    pub(super) fn finish(&mut self) {
        while let Some(one) = self.rest.pop() {
            one(self);
        }
    }

    /// The copy of what stands at a place, if there is one, or else that which `make` gives.
    pub fn once<T: ?Sized, P: Clone + 'static>(
        &mut self,
        at: &T,
        make: impl FnOnce(&mut Self) -> P,
    ) -> P {
        let key = key::<T, P>(at);
        if let Some(one) = self.known.get(&key).and_then(|one| one.downcast_ref::<P>()) {
            return one.clone();
        }

        let made = make(self);
        self.known.insert(key, Box::new(made.clone()));
        made
    }

    /// The copy of an object. With a single name, nothing else leads to it but a way back to where the
    /// copy began.
    #[inline]
    pub fn pointer<P: Pointer>(&mut self, one: &P) -> P {
        if one.names() == 1 && !self.is_outside && self.starts.is_empty() {
            return self.alone(one);
        }
        self.known_or_new(one)
    }

    /// The copy of an object that may come again.
    #[inline(never)]
    fn known_or_new<P: Pointer>(&mut self, one: &P) -> P {
        let is_outside = std::mem::take(&mut self.is_outside);
        let is_alone = one.names() == 1;
        if is_alone && is_outside && P::Inside::GOES_ROUND {
            self.starts.push(one.look(place));
        }

        let copy = match is_alone && !self.is_start(one.look(place)) {
            true => self.alone(one),
            false => one.look(|inside| self.once(inside, |copies| copies.begin(one, inside))),
        };
        self.is_outside = is_outside;
        copy
    }

    /// Whether the copy may have begun with what stands at a place. Of many starts, `known` says it.
    fn is_start(&self, at: *const ()) -> bool {
        self.starts.len() > FEW || self.starts.contains(&at)
    }

    /// The copy of an object that comes only once. A long chain of them goes on later.
    fn alone<P: Pointer>(&mut self, one: &P) -> P {
        if self.deep == DEEP || P::Inside::LATE {
            return one.look(|inside| self.begin(one, inside));
        }
        self.deep += 1;
        let copy = P::begun(one.look(|inside| inside.apart_in(self)));
        self.deep -= 1;
        copy
    }

    /// A new object for `inside`, which goes on once it is known.
    fn begin<P: Pointer>(&mut self, one: &P, inside: &P::Inside) -> P {
        let copy = P::begun(inside.begin(self));
        if P::Inside::GOES_ROUND {
            let (from, to) = (one.clone(), copy.clone());
            self.rest.push(Box::new(move |copies| {
                from.look(|from| copies.fill(from, &to));
            }));
        }
        copy
    }

    /// The copy that everything else is in, of something without its pointer at hand.
    fn root<P: Pointer>(&mut self, inside: &P::Inside) -> P {
        self.is_outside = false;
        let copy = self.once(inside, |copies| P::begun(inside.begin(copies)));
        self.fill(inside, &copy);
        copy
    }

    /// Does what is left for an object. Something that is found by objects is being changed all the while: one
    /// of these that looks into it to say where it goes would see too little, and stops instead.
    fn fill<P: Pointer>(&mut self, from: &P::Inside, to: &P) {
        if P::Inside::LATE {
            to.change(|to| from.finish(self)(to));
        } else {
            to.change(from.finish(self));
        }
    }
}

/// The key of what stands at a place and is copied behind a pointer of the type `P`.
fn key<T: ?Sized, P: 'static>(at: &T) -> Key {
    (place(at), TypeId::of::<P>())
}

/// Where something stands.
fn place<T: ?Sized>(at: &T) -> *const () {
    std::ptr::from_ref(at).cast()
}
