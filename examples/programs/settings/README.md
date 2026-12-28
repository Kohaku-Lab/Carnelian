# Settings

Reads `name = value` lines, checks them, and gives a `Server` or an error that says what is wrong.

- Each first line says which errors come out: `-> Server raises MissingSetting, SettingsError`. In Rust that
  is a `Result` with an `enum` of the two.
- `read_text(path) or raise SettingsError(...)` raises an error of its own and keeps the first as its
  cause.
- `load_or_stop` is for a program that cannot go on without its settings: `or stop` ends it and names the
  line, the error and its causes.
