# Tasks

Keeps a list of things to do, which typed lines change. All of it is Carnelian, in three files.

- `command.crn` turns a line into a `Command`. `match line.split():` takes the words apart, so
  `case ["done", number]:` says how the line looks and gives the number a name at once.
- `task.crn` has the tasks. Each is open, or done on a day: `State.Done(on)`. The day is only there when there
  is one.
- `main.crn` does what each `Command` says. A new kind of command that nobody handles there is not compiled.

Both files have errors of their own, and `main` has an `except` for each.

```sh
carnelian run examples/programs/tasks/main.crn
```
