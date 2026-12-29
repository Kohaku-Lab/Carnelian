# Ledger

Keeps the accounts of a household for two months. All of it is Carnelian, in three files.

- `money.crn` has `Money`, a `struct` that counts cents. `implement Money:` gives it `+`, `-`, `<` and the way it is
  written, so the other files read like the sums they do. `amount("12.50")` makes one from a text.
- `accounts.crn` has the accounts. `Savings` and `Credit` are kinds of `Account`, and each says what happens at the end
  of a month. The ledger holds `list[any Account]` and does not ask which kind it has.
- `Month` is for a `with`: it writes the head of the month, and what became due when its lines are over.
- `main.crn` does what each line says. One that cannot be done is written down with the reason, and changes nothing.

```sh
carnelian run examples/programs/ledger/main.crn
```
