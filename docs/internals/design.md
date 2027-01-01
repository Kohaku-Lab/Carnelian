# How the language is decided

Carnelian is a language of its own. It takes much from Python, and it lives beside Rust in one project.

## The first principle

**Someone who does not know the rules can still read what a program does.** They may ask why a word is there. They never misread
the logic. Writing needs the rules, reading does not.

## What follows from it

- Python's form where the meaning is the same. A new, whole word where it is not.
- What the compiler can work out is not written. What changes the reader's judgement is.
- What concerns the caller stands in the first line of a function: `mutable`, `own`, `yield`, `raise`.
- Without a word, a program is convenient. Where it has to be fast, add a word at that place. Nothing else has to change.
- An edge case is a compile error that offers its repair, and the repair is a word or two.

When two of these disagree, this order decides: easy to read and honest, then at home in Rust, then easy to write, then fast.

## When Python does something else

1. What will a reader take it to mean?
2. Does it agree with the rest of Carnelian?
3. Is the rule complete, or does it have exceptions?
4. What does Python do?

Python comes last on purpose. Its form is kept, and its surprises are not. For example, each `lambda` that a loop makes remembers
the value of its own iteration. [Coming from Python](../start/from-python.md) lists all such places.
