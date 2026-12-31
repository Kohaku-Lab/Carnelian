//! Objects that leave Python: to stand right inside of another thing, or as an argument that is handed over.

use std::sync::Arc;

use crate::own::at::At;
use crate::own::handed::held::State;
use crate::own::handed::{Held, Whole};
use crate::own::parts::{Ends, Trail};
use crate::shared::python::require;

/// All objects that one call or one change takes from Python, of any types.
///
/// First `ask` for each of them. When it refuses one, nothing has changed. After the last one, `take` them: none of
/// that can fail. No code of Python runs between the first and the last of these, and the thread stays attached.
#[derive(Default)]
pub struct Hands {
    /// Where the things are that leave.
    spots: Vec<usize>,
    /// The thing that they go into.
    into: Option<usize>,
    /// The objects of Python that end then. They stay until everything has moved.
    ends: Vec<(usize, Vec<Arc<dyn Ends>>)>,
}

impl Hands {
    /// What goes into a call.
    pub fn new() -> Self {
        Self::default()
    }

    /// What goes into another thing.
    pub fn into<T: ?Sized>(of: &(impl At<T> + ?Sized)) -> Self {
        Self { into: of.trail().map(|trail| trail.spot().0), ..Self::default() }
    }

    /// Whether an object can leave, or why not.
    pub fn ask<W: Whole>(&mut self, one: &Held<W>) -> Result<(), String> {
        require();
        one.with(|state| match state {
            State::Whole(one) => self.whole(one),
            State::Place(_) => Err(but_a_copy("it stands in another place already")),
            State::Gone(why) => Err(why.to_string()),
        })
    }

    /// The same for a thing that stands alone.
    fn whole<W: Whole>(&mut self, one: &W) -> Result<(), String> {
        let spot = one.spot();
        if self.spots.contains(&spot) {
            return Err(but_a_copy("the same object cannot stand in two places"));
        }

        // A thing without parts has no names, so nothing goes into it, and only its pointer holds it.
        let others = one.holders() - 1;
        let ends = match one.trail() {
            Some(trail) if self.into == Some(trail.spot().0) => {
                return Err("an object cannot stand right inside of itself".to_owned());
            }
            Some(trail) => Trail::only_python(trail, others),
            None => (others == 0).then(Vec::new),
        };

        let still = "something else still has this, so it cannot stay here alone";
        let ends = ends.ok_or_else(|| but_a_copy(still))?;
        if !one.is_free() {
            return Err("this object is in use now".to_owned());
        }
        self.spots.push(spot);
        self.ends.push((spot, ends));
        Ok(())
    }

    /// The thing itself, of an object that was asked for. From now on the object says that `to` has it.
    pub fn take<W: Whole>(&self, one: &Held<W>, to: &str) -> W::Inside {
        let gone = but_a_copy(&format!("this was given to {to}"));
        let State::Whole(whole) = one.leave(gone) else {
            unreachable!("what was asked for stands alone");
        };

        // What Python has of its parts goes first, because each of these holds the thing.
        let spot = whole.spot();
        let ends = self.ends.iter().filter(|(of, _)| *of == spot);
        ends.flat_map(|(_, all)| all).for_each(|one| one.end(to));
        whole.alone().expect("everyone who holds what was asked for is known")
    }
}

/// Why something cannot leave, with the way to go on.
fn but_a_copy(why: &str) -> String {
    format!("{why}; give copy.copy(...)")
}
