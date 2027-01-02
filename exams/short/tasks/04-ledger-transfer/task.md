# Atomic Ledger & Transfer System

Implement a multi-account financial ledger that supports hierarchical error reporting and atomic batch transactions with full rollback on failure.

## Domain Model

Each account has:

- `id`: non-empty string with no whitespace.
- `balance`: 64-bit integer in cents (`>= 0`).
- `limit`: 64-bit integer maximum amount allowed for a single `WITHDRAW` or outgoing `TRANSFER` (`> 0`).
- `frozen`: boolean (initially `false`).

## Error Hierarchy

Ledger failures belong to two top-level categories under a base `LedgerError`:

1. `AccountError`:
   - `DuplicateAccount`: `account <id> already exists`
   - `AccountNotFound`: `account <id> not found`
   - `AccountFrozen`: `account <id> is frozen`
2. `TransactionError`:
   - `InvalidAmount`:
     - `initial balance cannot be negative` (for `OPEN` with `balance < 0`)
     - `limit must be positive` (for `OPEN` with `limit <= 0`)
     - `amount must be positive` (for `DEPOSIT`, `WITHDRAW`, `TRANSFER` with `amount <= 0`)
     - `cannot transfer to same account` (for `TRANSFER` when `src == dst`)
   - `LimitExceeded`: `amount <amount> exceeds limit <limit> for <id>`
   - `InsufficientFunds`: `account <id> has <balance>, needs <amount>`

Every time a `LedgerError` occurs (whether from a standalone command or inside a batch), increment the counter for its category (`AccountError` or `TransactionError`).

## Validation Order

- `OPEN <id> <balance> <limit>`:
  1. `id` already exists -> `AccountError/DuplicateAccount`
  2. `balance < 0` -> `TransactionError/InvalidAmount` (`initial balance cannot be negative`)
  3. `limit <= 0` -> `TransactionError/InvalidAmount` (`limit must be positive`)
- `FREEZE <id>` / `UNFREEZE <id>` / `BALANCE <id>`:
  1. `id` not found -> `AccountError/AccountNotFound`
- `DEPOSIT <id> <amount>`:
  1. `amount <= 0` -> `TransactionError/InvalidAmount` (`amount must be positive`)
  2. `id` not found -> `AccountError/AccountNotFound`
  3. `id` frozen -> `AccountError/AccountFrozen`
- `WITHDRAW <id> <amount>`:
  1. `amount <= 0` -> `TransactionError/InvalidAmount` (`amount must be positive`)
  2. `id` not found -> `AccountError/AccountNotFound`
  3. `id` frozen -> `AccountError/AccountFrozen`
  4. `amount > limit` -> `TransactionError/LimitExceeded`
  5. `amount > balance` -> `TransactionError/InsufficientFunds`
- `TRANSFER <src> <dst> <amount>`:
  1. `amount <= 0` -> `TransactionError/InvalidAmount` (`amount must be positive`)
  2. `src == dst` -> `TransactionError/InvalidAmount` (`cannot transfer to same account`)
  3. `src` not found -> `AccountError/AccountNotFound`
  4. `dst` not found -> `AccountError/AccountNotFound`
  5. `src` frozen -> `AccountError/AccountFrozen`
  6. `dst` frozen -> `AccountError/AccountFrozen`
  7. `amount > src.limit` -> `TransactionError/LimitExceeded`
  8. `amount > src.balance` -> `TransactionError/InsufficientFunds`

## Input Format and Commands

- Input is UTF-8 text separated by `\n`. Blank lines and lines whose first non-whitespace character is `#` are ignored.
- Standalone commands (outside a batch):
  - `OPEN <id> <balance> <limit>`
  - `FREEZE <id>`
  - `UNFREEZE <id>`
  - `DEPOSIT <id> <amount>`
  - `WITHDRAW <id> <amount>`
  - `TRANSFER <src> <dst> <amount>`
  - `BALANCE <id>` — prints `BALANCE <id>: <balance> (<status>)` where `<status>` is `frozen` or `active`.
  - `REPORT` — prints all accounts sorted lexicographically by `id`:
    `ACCOUNT <id>: balance=<balance> limit=<limit> status=<active|frozen>`
    followed by:
    `ERRORS AccountError=<n1> TransactionError=<n2>`
  - Standalone mutation commands produce no output on success. If a standalone command raises a `LedgerError`, leave state unchanged and print:
    `ERROR [<Category>/<ErrorName>]: <message>`
- Atomic batches:
  - `BEGIN <batch_id>` starts a batch; `COMMIT` ends it.
  - Inside a batch, commands are numbered starting at step `1` (ignoring blank and `#` lines). Allowed batch operations are `OPEN`, `FREEZE`, `UNFREEZE`, `DEPOSIT`, `WITHDRAW`, `TRANSFER`.
  - Operations execute sequentially and see earlier operations from the same batch.
  - If all operations succeed when `COMMIT` is reached, commit the changes and print:
    `COMMIT <batch_id>: <count> ops`
  - If step `<s>` raises a `LedgerError`, **roll back all changes from steps `1..s-1`** (restoring all balances, freeze flags, and removing any accounts opened in the batch), ignore all remaining lines in the batch up to and including `COMMIT`, and print:
    `ROLLBACK <batch_id> step <s> [<Category>/<ErrorName>]: <message>`

All inputs follow valid command syntax and integer arguments fit within signed 64-bit integers.
