//! Another thread that waits for its turn while objects move from one place to another.

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::own::handed::tests::{attached, hp, kids, object, One, Player};
use crate::own::handed::{put, Hands, Held, Name, OwnList, Part, Runs};

/// An object of Python for a player.
#[pyclass(frozen)]
struct Shell {
    value: One,
}

/// The binding of these tests.
struct Here;

impl Runs for Here {
    fn run<T>(call: impl FnOnce() -> T) -> PyResult<T> {
        Ok(call())
    }
}

impl Part<Here> for Player {
    type Given = One;

    const IS_VALUE: bool = false;

    fn shown(py: Python<'_>, name: impl Name<Self>) -> PyResult<Py<PyAny>> {
        Ok(Py::new(py, Shell { value: Held::part(name) })?.into_any())
    }

    fn alone(self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let value = Held::whole(crate::own::python::shared(self));
        Ok(Py::new(py, Shell { value })?.into_any())
    }

    fn convert(given: &Bound<'_, PyAny>) -> PyResult<One> {
        Ok(given.cast::<Shell>()?.get().value.clone())
    }

    fn ask(_: Python<'_>, given: &mut One, hands: &mut Hands) -> PyResult<()> {
        hands.ask(given).map_err(pyo3::exceptions::PyTypeError::new_err)
    }

    fn take(given: &mut One, hands: &Hands, to: &str) -> Self {
        hands.take(given, to)
    }

    fn becomes(given: One, name: impl Name<Self>) {
        given.becomes(name);
    }
}

/// Whether another thread gets its turn during a change. It waits for the lock of Python from before the change, and
/// longer than a turn takes, so Python gives the lock to one that waits as soon as this one lets go. That is this
/// other thread, unless another test waits, too. When it has its turn, it does `after`.
fn comes_between(change: impl FnOnce(Python<'_>), after: impl FnOnce() + Send) -> bool {
    let came = AtomicBool::new(false);
    let (tell, heard) = mpsc::channel();

    Python::attach(|py| {
        thread::scope(|scope| {
            let other = scope.spawn(|| {
                tell.send(()).unwrap();
                Python::attach(|_| {
                    came.store(true, Ordering::SeqCst);
                    after();
                });
            });
            heard.recv().unwrap();
            thread::sleep(Duration::from_millis(20));

            // The other one can end only when this one lets go, also after a panic.
            let done = catch_unwind(AssertUnwindSafe(|| change(py)));
            let is_between = came.load(Ordering::SeqCst);
            let other = py.detach(|| other.join());
            done.and(other).map_or_else(|panic| resume_unwind(panic), |()| is_between)
        })
    })
}

/// A list of Python with these objects.
fn listed<'py>(py: Python<'py>, all: &[One]) -> Bound<'py, PyList> {
    let shells = all.iter().map(|one| Py::new(py, Shell { value: one.clone() }).unwrap());
    PyList::new(py, shells).unwrap()
}

/// What another thread finds of objects that have moved: each stands in its place, and goes nowhere else.
fn have_moved(all: &[One]) {
    for (at, one) in all.iter().enumerate() {
        assert_eq!(hp(one), Ok(at as i64));
        let why = Hands::new().ask(one).unwrap_err();
        assert_eq!(why, "it stands in another place already; give copy.copy(...)");
    }
}

/// Does the same several times, because another test may have the turn that this one looks for.
fn rounds(test: impl Fn()) {
    attached(|| (0..20).for_each(|_| test()));
}

#[test]
fn a_waiting_thread_comes_when_somebody_lets_go() {
    attached(|| {
        let lets_go = |py: Python<'_>| py.detach(|| thread::sleep(Duration::from_millis(200)));
        assert!(comes_between(lets_go, || ()));
        assert!(!comes_between(|_| (), || ()));
    });
}

#[test]
fn nobody_comes_between_the_checks_and_the_move_into_a_field() {
    rounds(|| {
        let team = object(9, &[7]);
        let all = [object(0, &[]), object(1, &[2])];

        let change = |py: Python<'_>| {
            let of = team.fixed().unwrap();
            let given = listed(py, &all);
            put::<Here, Player, Vec<Player>>(&given, of, "kids", |p| &p.kids, |p| &mut p.kids)
                .unwrap();
        };
        assert!(!comes_between(change, || have_moved(&all)));
    });
}

#[test]
fn nobody_comes_between_the_checks_and_the_move_into_a_list() {
    rounds(|| {
        let team = object(9, &[]);
        let all = [object(0, &[]), object(1, &[2])];
        let list = Python::attach(|py| OwnList::made::<Player, Here>(py, kids(&team)).unwrap());

        let change = |py: Python<'_>| {
            list.call_method1(py, "extend", (listed(py, &all),)).unwrap();
        };
        assert!(!comes_between(change, || have_moved(&all)));
    });
}
