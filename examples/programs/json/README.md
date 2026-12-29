# JSON

Reads a JSON text into a value, looks into it, and writes it again. All of it is Carnelian, in three files.

- `value.crn` has the enum `Json`. A list holds values of the same enum, and an object holds them by name, so
  one `match` in `written` is enough for all that JSON can say.
- `reader.crn` goes through the text letter by letter. Its methods call each other, and each says that it
  `raises JsonError`, which knows the place of the mistake.
- `main.crn` takes both, adds up an order, and shows what is said about five broken texts.

```sh
carnelian run examples/programs/json/main.crn
```
