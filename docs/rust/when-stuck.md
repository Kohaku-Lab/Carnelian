# When a crate does not fit

The compiler reads the signatures of a crate and checks your call against them. It refuses a call that it cannot express.
Try these in order.

```mermaid
flowchart TD
    no["a call is refused"] --> says{"does the message<br/>offer a repair?"}
    says -->|yes| repair["do that"]
    says -->|no| other{"another function<br/>for the same thing?"}
    other -->|yes| use["call that one"]
    other -->|no| few{"a few lines<br/>of Rust?"}
    few -->|yes| body["a rust: body"]
    few -->|no| beside["a .rs file beside it"]
    body --> tell["tell us"]
    beside --> tell
```

## 1. Read the message

It names the call and the reason. These come up most:

| What is wrong | What to do |
|---|---|
| The crate needs a feature | In a project, run `cargo add reqwest --features json`. |
| The method belongs to a trait | Import the trait as well: `from rust.tokio.io import AsyncReadExt`. |
| The call does not say which type it gives | Say it in brackets: `from_str[Value](text)`, `reply.json[User]()`. |
| The crate takes the value away | Write `own` before the type of the parameter. |
| The result borrows from something | Use it where you got it, and keep only what you need: `found.as_str()`. |
| Another thread calls your function | Give it numbers and texts. A list or an object belongs to one thread. |

## 2. Look for another way in

Many crates have a second function for the same thing. A builder often works where a macro does not. The
[standard library](../library/README.md) covers JSON, CSV, HTTP, SQLite, regular expressions and dates.

## 3. Write the body in Rust

A `rust:` block is the whole body of a function. The first line stays Carnelian, so everybody else calls it as usual:

```python
def distinct_words(words: own list[str]) -> own list[str]:
    """The words in order, each of them once."""
    rust:
        let mut words = words;
        words.sort();
        words.dedup();
        words
```

`own list[str]` is a `Vec<String>` here. The [table of types](types.md) has the others. The compiler
believes the first line, so let it say what the Rust does.

## 4. Put a Rust file beside it

For more than a few lines, write a `.rs` file in the same Cargo project, and import from it:

```py
from rust.crate.catalog import normalize
```

[Your own Rust in a program](cargo-project.md#your-own-rust-in-a-program) has all the files.

## 5. Tell us

[Report it](../../CONTRIBUTING.md#report-a-problem) with the crate, its version and the call. Such reports decide which
signatures come next.

---

[For Rust: all pages](README.md)
