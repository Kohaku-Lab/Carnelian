# The binding for Python

What an `export` line names gets a module `python` at the end of the Rust file. `check/declarations/python.rs`
says what may go over. In the new generator `backend/python/exports` takes the checked declarations,
Rust layout and default expressions from `form`. The binding and the `.pyi` stub read the same forms
(`form/rust/python.rs`). The older generator fills them in `lower/python/`.

## Importing a file

`carnelian.allow_imports()` (`src/carnelian/importing.py`) puts a hook into `sys.path_hooks`, which is the `FileFinder` of Python with
one more kind of file at the end. So Python itself decides where a module is looked for, and an extension module, a `.py` or a
`.pyc` in the same folder comes before a `.crn`. It has to be asked for: a hook that is always there would cost every
start of Python something.

`cargo/running/extension.rs` builds the library. All files that take names from each other go into one
(`linked.rs`), because two libraries with `Price` would have two classes of that name. A file that the imported one does not need is
left out when it is wrong. The library has a module for each file, and the names of it go into the module that Python made.

The name of a library has a number that stands for everything that went into it. When a library of that name is there, cargo is not
asked. Windows does not let anybody write over a library that is in use, and this way nobody has to. Only one process at a time
builds a project (`Project::lock`); the others wait and find the library.

## Why an object stays in Rust

A class becomes a `pyclass` that holds the struct. A method call borrows it, whatever its size. The other way
would be an object of Python that is turned into a struct for each call; then a lookup in a large index
would cost as much as making the index.

The price is that a field comes out as a copy. PyO3 alone gives a plain list there, and
`user.tags.append("x")` does nothing without a word. Here such a copy refuses to change:

- a list, dict or set is of a subclass whose changing methods raise (`ListCopy`, `DictCopy`, `SetCopy`), so it is still a
  `list` for `isinstance`, `==` and `json`;
- an object has a flag, `is_part`, which its setters and its `mutable` methods look at.

`copy.copy(...)`, `list(...)` and `dict(...)` give one that can be changed.

The stub says the same: a field that is a list is a `Sequence` to read and takes a list, so a type
checker finds the `append` before anybody runs it.

## Enums

An enum is a class that holds the value, with a class below it for each kind. Python makes objects of those, so
`isinstance(x, Shape.Circle)` and `case Shape.Circle(r):` work, and `__match_args__` has the order of the parts. A
kind that holds nothing is one object that is made once. All of them are `frozen`: nothing in Python can change one, so a
part that comes out can only be a copy that says so.

## Methods that the language calls

`__len__`, `__add__` and the others keep their names in Python (`backend/python/functions/special.rs`). `__enter__` that
gives the object itself gives the very object that Python holds.

A method that a trait has for all of its types goes over with each class, since Python knows no traits.

## Types of other files

The class belongs to the binding of its own file. Another binding gives such a value to that one
(`sources/near.rs`), so that Python sees one class. `add_to` has to be called for both.

## How much of a result is new

`best(users)` gives one of the users. In Python that is the same object, and here it is a copy of it. The
check of sharing knows whether a result may be something that the function was given
(`Checker::returning`), or may have something like that in it (`keeping`). From that comes `Owns`:

| `Owns` | The result | What can be changed |
|---|---|---|
| `All` | is new | everything |
| `Outside` | is a new list or dict with old things in it | the list, not what is in it |
| `Nothing` | may be an argument, or a part of one | nothing |

What goes in has no such mark. `Team(ann)` copies `ann`, and nobody can see from Rust that Python changes
`ann` later. The language guide says so.

## What changes in place

A `mutable` object is borrowed. A `mutable` list or dict is copied to Rust, changed there, and its items are
put back into the same list, also when the function raises. The objects in it would be others afterwards,
so a list of objects cannot be `mutable` for Python.

Two arguments that are one object in Python are two in Rust. Where the types allow it (`may_hold`), the
binding keeps the object of Python beside its value (`crn::Given`) and looks before the call (`crn::apart`).

## The lock of Python

`Function.releases` holds what the mark says. Without that, `lower/python/long.rs` decides: it looks for a loop or something
that waits, in the function or in one that it calls, and for a parameter that is an object of Python (`Way::Object`). Lists
and dicts are already copied when the call begins, so they are no reason to keep the lock.

The call then stands in `py.detach(...)`, inside of `crn::run`, so that a stop is caught where the lock is held again. What the
closure needs of an object is borrowed before it, because `PyRef` belongs to the lock. While it is borrowed, another thread that
wants to change the object gets the error of PyO3.

### Calls made by the new generator

`Pointers::Python` uses a frozen Python wrapper around a Rust handle. A new wrapper can still refer to
the same data: `team.lead.hp -= 5` changes the player that the team holds. A getter for a collection
returns a snapshot, not a way to edit the field. `add_to` calls `carnelian_std::shared::python::own`
before it creates any objects. These handles require a single CPython runtime, its main interpreter and
a GIL. Attachment is checked by the handle, not inferred from the presence of a Python frame.

When a collection can occur twice, `Objects` in `backend/python/sources/containers` keeps one table for
the call. The input key is the Python object's address; the table holds the object and its converted
handles. The output key is the handle's address. A mutable argument also supplies its Python object for
the output table, so returning that handle gives back the original Python container. Repeated mutable
arguments are written back once, including when the call raises or stops. Two read-only arguments can
convert the same object to different types. A mutable argument cannot do that or overlap a view.

The private `detached` functions accept plain data. An input seen twice instead takes the attached
branch. When an output could repeat an earlier handle, the private function numbers collections in
argument order, then result order, outside first. A repeated collection occupies one position with no
children. `Returned` uses the pairs of positions to recover the original handles. No Python object or
shared handle needs to go into `py.detach`.

### Thread-local handles in the older step generator

A class or an enum that can hold an object has just one field in its Python wrapper: `owner::Local<T>`.
Plain enums need no thread check. The private fields of `Local` are the creating
thread's `ThreadId` and a `ManuallyDrop<T>` holding the Rust handle. `Local::get` checks the thread
before returning a reference. The generated accessors, methods, comparisons and conversions, including
conversions inside collections, use that check. A fresh Python wrapper can hold the same Rust object.
Neither `Local` nor the wrapper derives traits that read its contents. There are no Python references
to traverse inside the handle.

A handwritten PyO3 function can ask for a shared `PlayerRef` or for a `Player` by value. Both check
the owner thread before reading the handle. The latter clones the outer data only: replacing a field
leaves the Python object unchanged, but a field that is itself a handle still points to the same object.

The GIL is not a condition of memory safety. Only the owner drops the handle. On another thread even
changing the `Rc` count would be unsafe, so the handle and everything reachable from it can leak for the
life of the process. Very late in thread shutdown, `std::thread::current()` can panic if Rust's thread
state is already gone. A panic during destruction can abort the process.

The checker propagates two facts from callees to callers. A known object access rules out releasing the
GIL, including an explicit request. A `rust:` block or a call without a visible body rules out automatic
release, but not an explicit request on a function that takes and returns plain data. Reading a lazy
constant can run its initializer, so it contributes the same facts as a call. These checks also cover
class and enum constants and the expressions for omitted arguments.

A package function cannot reach Carnelian objects except through the values the caller supplies.
Calls with plain arguments and results can release the lock. A receiver, argument or callback that
can carry an object keeps it held. This differs from `rust:` in the same module, which has access to
the enclosing program.

## Errors and stops

`raised` finds out which error it has and makes its exception, with its fields, and does the same for the
cause. A type for several errors is only a way to get to the one that it is.

A stop is a panic in Rust. `crn::run` catches it and gives a `RuntimeError` with its text. Rust writes a line
to the terminal before that can happen, so a hook keeps quiet while a function of the binding runs. Other
panics are written as before.

## Names

Every function of the binding is called `call_...`, and those for fields `get_...` and `set_...`. A method of
the user can be called `new`, `changed` or `set_name` without meeting one of ours.
