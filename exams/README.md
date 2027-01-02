# Exams for AI agents

How well does an AI write Carnelian, a language it has never seen? It reads [one page](../docs/agents.md) and solves tasks. Here are
the tasks, every answer as it was handed in, and the program that marks them.

## Ten short tasks, without a compiler

Each task is a program that reads text and prints text: a store, an expression parser, a report, a route finder and so on. The writer
could not compile or run anything, so these are first drafts. A task counts when the program compiles and prints the right text for
every case.

| Round | GPT 6.3 Astra | Gemini 4 Neon | Gemini 4 Neon | Together |
|---|---:|---:|---:|---:|
| 1 | 9 | 9 | 7 | 25 of 30 |
| 2 | 5 | 9 | 9 | 23 of 30 |
| 3 | 10 | 9 | 10 | 29 of 30 |

That is **77 of 90**. Each cell is a new writer that had seen no earlier round. What to know about these numbers:

- Between the rounds, we repaired the compiler and rewrote the page, and the mistakes of the writers said where. The tasks stayed the
  same. So round 3 shows what the repairs did for these ten tasks, and less about others.
- Some answers that failed were right, and the compiler refused them by mistake. They count as failed. Today's compiler accepts
  several of them, so marking them again gives a higher number than the table.
- Another Gemini 4 Neon read the whole documentation in place of the page, and solved 9. It is not in the table.
- GPT 6.3 Astra also wrote the ten in Python and in Rust, which it knows well: 10 of 10 in both. Carnelian is not easier to get
  right for an AI than a language that it knows.

The same ten tasks, all by GPT 6.3 Astra, with comments, counted with the `o200k_base` tokenizer:

| | Tokens | Lines that are not empty |
|---|---:|---:|
| Rust | 13,507 | 1,559 |
| Carnelian, round 1 | 12,281 | 1,371 |
| Carnelian, round 2 | 12,306 | 1,314 |
| Carnelian, round 3 | 10,419 | 1,109 |
| Python | 11,178 | 1,252 |

Gemini 4 Neon writes longer programs: 15,870 and 16,622 tokens in round 3. We have no Rust of it to compare.

To mark a folder of answers:

```sh
python exams/short/mark.py exams/short/answers/round-3/astra3
```

`answers/other` has the ones in Python and Rust.

## Three larger tasks, with every tool

Here the writer could compile, run and measure as often as it liked. One writer took each task, so a row is one example and no average.

| Task | Writer | Hidden checks | |
|---|---|---:|---|
| [make a Python module faster](open/tasks/hot-module/task.md) | GPT 6.3 Astra | 12 of 12 | 3.39 s became 0.061 s, and no other file changed |
| [a tool that reads logs](open/tasks/log-tool/task.md) | Gemini 4 Neon | 17 of 18 | the task does not say what to print for an empty report |
| [an interpreter of a small language](open/tasks/tiny-language/task.md) | Gemini 4 Neon | 36 of 36 | `fib(30)` takes 154 ms in it, and 136 ms in CPython, both with the start |

The module became 55 times as fast, but not from the language alone: the writer also found a better algorithm. The same algorithm in
Python takes 0.81 s. So the algorithm gives a factor of 4.2, and Carnelian one of 13.

The writer of the log tool had an older compiler on its path and used it for some of the work. The result was built and marked with
the right one.

To mark one, give the folder of the answer and the command that runs it:

```sh
python exams/open/tasks/tiny-language/hidden/check.py exams/open/answers/tiny-language --run "path/to/pebble"
```
