# The binding for Python

What an `export` line names gets a module `python` at the end of the Rust file.

| Question | Where |
|---|---|
| what may go over | `check/declarations/python.rs` |
| which functions let go of the lock | `check/declarations/module/gil.rs`, `program/detaching/` |
| the declarations as Python sees them | `backend/python/exports/`, into the forms of `form/rust/python/` |
| the binding, and the `.pyi` stub | the rest of `backend/python/`; both read these forms |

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

What the `pyclass` holds is a pointer (`carnelian_std::shared::python`), and several of them can lead to one object. So
`team.lead.hp -= 5` changes the player that the team holds, and `Team(ann)` keeps `ann` herself. Python may get another
wrapper each time, so `==` finds that two are the same and `is` does not.

A list, a dict or a set is one of Python on the other side, and its items are converted. A field therefore comes out as a
copy. With a plain list, `user.tags.append("x")` would do nothing without a word, so the copy refuses to change: it is of a
subclass whose changing methods raise (`ListCopy`, `DictCopy`, `SetCopy`). It is still a `list` for `isinstance`, `==`
and `json`. `list(...)` and `dict(...)` give one that can be changed. The objects in it are the same as in the field.

The stub says the same: a field that is a list is a `Sequence` to read and takes a list, so a type
checker finds the `append` before anybody runs it.

A list or dict whose items stand right in it (`list[own Player]`) is no copy. Python gets an `OwnList` or `OwnDict` that is the
one of the object, so `append` changes it there, and the stub says `MutableSequence` or `MutableMapping`.

## Enums

An enum is a class that holds the value, with a class below it for each kind. Python makes objects of those, so
`isinstance(x, Shape.Circle)` and `case Shape.Circle(r):` work, and `__match_args__` has the order of the parts. A
kind that holds nothing is one object that is made once. All of them are `frozen`: nothing in Python can give a part another
value. A list in one comes out as a copy that refuses to change, and an object as itself.

## Methods that the language calls

`__len__`, `__add__` and the others keep their names in Python (`backend/python/functions/special.rs`). `__enter__` that
gives the object itself gives the very object that Python holds.

A method that a trait has for all of its types goes over with each class, since Python knows no traits.

## Types of other files

The class belongs to the binding of its own file. Another binding gives such a value to that one
(`sources/near/`, and `sources/handed/near.rs` for one that can stand in another), so that Python sees one class. `add_to` has to be called for both.

## A call

```mermaid
sequenceDiagram
    participant P as Python
    participant B as the binding
    participant F as the function in Rust
    P->>B: total([1, 2])
    B->>B: convert each argument, or raise TypeError
    B->>F: call it, without the lock of Python where that is safe
    F-->>B: a value, an error or a stop
    B->>B: write changed lists, dicts and sets back, also after an error
    B-->>P: the value, or an exception
```

A stop becomes a `RuntimeError` (`crn::run`), and an error of the program its own exception (`raised`).
[The lock of Python](#the-lock-of-python) says when it is let go.

## What comes out, and what goes in

`crn::Owns` says whether Python may change what it gets. What a function gives is `Owns::All`, and what an object or an enum holds
is `Owns::Nothing`. That is about the list, the dict or the set alone. The objects in it are pointers in either case.

| Python has | Rust gets | Afterwards |
|---|---|---|
| an object of an exported class | the pointer, or [the place](#what-stands-right-inside-of-something-else) where it stands | both see every change |
| a list, a dict or a set | a new one, with the items converted | |
| the same for a `mutable` parameter | a new one | the items are put back into the same list, also when the function raises |

The check refuses a `mutable` list of lists or of objects for Python, since a change in an item would not be seen there
(`change_is_seen`).

A list can come twice in one call. In Rust it has to be one list then, too. Where the types allow that, `Objects`
(`backend/python/sources/containers/`) keeps one table for the call:

- **In:** the address of the Python object leads to the pointer that it became.
- **Out:** the address of the pointer leads to the object of Python. So a function that gives back its `mutable` argument
  gives the very list that it got.
- **Written back** once, however often the list came.

Two arguments that are only read may convert the same list to different types. A `mutable` one may not, and it may not be a
`view` at the same time.

## What stands right inside of something else

Such a thing has no pointer. So a class whose objects something in the project has as its own (`Needs::hands_over`, which knows all
files) holds a `Held` in Python: a pointer, a place, or why there is nothing any more. Other classes hold the pointer itself.
`carnelian_std::own::handed` has all of it, and the list and the dict that Python gets, so that one class serves every file.
`backend/python/handed/` writes what depends on the program.

**A place** is a name as Carnelian has them (`Field`, `Item`, `Entry`), noted among the names of the thing. Two things differ:

- It gives way. What moves something asks for the names of Carnelian, which stop it, and then ends those of Python with its line.
  All that can stop comes before the first name ends.
- For the time of a call it is pinned, and stops a move like any other name.

**To put an object somewhere** has four steps for everything that one call or one change moves, of all types together
(`Part`):

1. `convert` each argument. That may run code of Python. A list or tuple of objects is only noted.
2. `ask` for each. The lists are read now. Everything that may refuse does so here.
3. `take` each. This cannot fail.
4. `becomes`: the object of Python stands for its new place.

From the first `ask` to the last `becomes`, no code of Python runs and the thread stays attached. The lines that the compiler writes
there have to keep that.

`Names::cells` knows the objects of Python for the parts of a thing. Before a thing leaves its pointer, each holder of the pointer and
of each name has to be one of these, or a name that goes on from there. If one is not, `ask` refuses. A name let go on a
detached thread stays, and refuses for good.

**A list of Python for a `view list[own T]`** is not one stretch of memory, so the function gets copies. `crn::lend` borrows
every source until the call is over, so that a copy is never different from it.

Which arguments may be a place follows from the type in the signature: `&dyn At<T>`, `&T` or `&mut T`. A function that may keep an
object takes the handle, which a place does not have (`placing` in `handed/calls.rs`):

| `Placing` | The function |
|---|---|
| `Take` | has the thing from now on. It leaves Python |
| `Keep` | may keep the list or dict. It leaves Python, and gets a pointer of its own |
| `Anywhere`, `Look` | uses it, or only looks at it, where it stands |
| `Change`, `Move` | changes it there, and may move what stands in it |

## Deep values

Rust clones, compares and frees a value of an enum by functions that call themselves for each level, so a very deep one
would use up the stack and end the process. Where values can stand right inside of each other (`Program::goes_deep`),
`backend/python/depth.rs` writes a function that measures them. It refuses more than `DEEPEST` levels where Python makes a
value, where it gets one, and where `pickle` takes one out of an object. So nothing that Python has is deeper.

A pointer between two levels ends the measure: a list that others share is not cloned with the value. Every `repr` of an object
or an enum counts its level in `carnelian_std::shared::python::inside`.

Rust has no such limit for its own values. It frees and compares them by recursion, as in every program of Rust.

## Pickle

`pickle` knows a thing by the address of its Python object. A wrapper is new each time, so two fields with one object
would become two. What has a pointer therefore goes as a `Kept` (`carnelian_std::shared::python::pickled`): there is one for
each pointer while somebody has it, found by its address in a weak dictionary. `pickle` holds all that it has met, which
keeps them until it is done.

| Step | For an object | For a list, dict or set |
|---|---|---|
| out | the wrapper gives its `Kept`, and that the fields | the `Kept` gives the items |
| back | the class fills the fields, without `__init__` | the `Kept` holds the items until a field says their type |

- A static method `__crn_unpickle` of each class does all steps back, as `pickle` has to find it by a name that can be
  imported. It checks the names of the fields, their number and types. The stub does not mention it.
- An enum has no pointer. Its value goes as the name of the variant and the parts, with a `Kept` of its own in
  something else, which is not shared. It has a copy of the value. A union goes as the name of its type and the value.
- A value of `std` cannot change, so it goes as the one of Python.
- Something right inside of another object has no pointer either. It goes among the fields of that one (`crn_parts`).
- The steps are `whole`, `shared` and `parts`. The names of fields stand apart from them, so a field may have any name.
- `pickle` asks a `Kept` once for its parts. When somebody asks again, the `Kept` looks whether it can be reached from
  what is in it now, and refuses the circle. Otherwise another pickler asked, or another thread. Nothing is noted about
  the way to a `Kept`, which differs from one pickler to the next.

`backend/python/pickling/` writes the fields by their types. What has no pointer goes by `ToPython` and `FromPython`, so a
type that can cross the boundary can be pickled.

`pickle` also needs the module of a class. `add_to` takes the name of the extension module. The library of
`allow_imports()` has a module for each file, and `importing.py` names all in it after the module that was imported,
which may be a link to the file. A file that nobody imported yet has a name by its place beside that one.

## The lock of Python

The pointers count without atomics and check that the thread is attached to Python. That needs one CPython with a GIL in the
process. `add_to` calls `carnelian_std::shared::python::own` before it makes any object, and that refuses anything else.

A function can run without the lock when nothing in it, or in what it calls, needs the pointers of Python.
`program/detaching/` answers three questions:

| Question | Where |
|---|---|
| what does a function use that rules it out: an object, `rust:`, a function as a value, another file? | `found.rs` |
| are the parameters and the result plain data through and through? | `boundary.rs` |
| does it take long, by a loop, a sort, a file or a call of a crate? | `long.rs` |

`export ... (release_gil=True)` asks for it, and is a mistake where the function cannot. Without the mark, a function that can
does so if it takes long. `Function.detaches` holds the answer.

Such a function exists twice. `form/detached.rs` makes the second one in the module `detached`, with pointers for one thread. Plain
data goes in and comes out (`carnelian_std::shared::crossing`), and only that call stands in `py.detach(...)`. An
argument that comes twice takes the way with the lock. When a list of the result may be one that went in, or come twice, both
sides number their lists in the same order, and `Returned` finds the one that each number means.

On Linux, a process of Python 3.12 that ends while a daemon thread runs may say `Inconsistency detected by ld.so`, in about one
of a thousand runs. A module of PyO3 without Carnelian does so, too, and nothing here works around it. The exit code stays as
it is, but for one run of ours that ended with 127.

## Errors and stops

`raised` finds out which error it has and makes its exception, with its fields, and does the same for the
cause. A type for several errors is only a way to get to the one that it is. What `because` said is the `__cause__` of the
exception. The errors that were under way before it are linked by `__context__`, each made once (`earlier` in
`backend/python/errors.rs`).

An exception has the one of the error above it as its base. An error in the place of that is asked for its own exception
(`__raised`), as only its file knows that. One that Python does not have is a `TypeError`.

A stop is a panic in Rust. `crn::run` catches it and gives a `RuntimeError` with its text. Rust writes a line
to the terminal before that can happen, so a hook keeps quiet while a function of the binding runs. Other
panics are written as before.

## Names

Every function of the binding is called `call_...`, and those for fields `get_...` and `set_...`. A method that the language
calls keeps its name, such as `__len__`. A method of
the user can be called `new`, `changed` or `set_name` without meeting one of ours.
