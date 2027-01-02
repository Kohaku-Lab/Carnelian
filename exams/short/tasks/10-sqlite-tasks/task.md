# In-Memory SQLite Task Tracker

Implement a task tracker backed by an in-memory SQLite database (`:memory:`) supporting projects, tasks, atomic transaction batches, and SQL reporting queries.

## Database Model

Store all data in an in-memory SQLite database (`:memory:`) with foreign keys enabled:

- **Projects**: uniquely identified by `name` (non-empty whitespace-free string).
- **Tasks**: uniquely identified by `code` (non-empty whitespace-free string), belonging to a project, with:
  - `priority`: integer in `1..5` (`1` is highest priority).
  - `assignee`: non-empty whitespace-free string.
  - `status`: one of `open`, `in_progress`, or `done` (newly created tasks start as `open`).
  - `title`: non-empty string (may contain spaces).

## Input Format

- Input is UTF-8 text separated by `\n`. Physical line numbers `<L>` are 1-based.
- Blank lines and lines whose first non-whitespace character is `#` are ignored.
- Standalone mutation commands succeed silently. Standalone errors print `ERROR line <L>: <reason>` and continue.

## Commands

### Mutation Commands (allowed both standalone and inside `BATCH`)

1. `PROJECT <name>`
   - Creates a new project `<name>`.
   - Error if `<name>` already exists: `duplicate project <name>`
2. `TASK <code> <project> <priority> <assignee> <title...>`
   - Creates a task with `status = open`. `<title...>` is all tokens after `<assignee>` joined by a single ASCII space `' '`.
   - Validation order:
     1. `<priority>` is not an integer in `1..5`: `invalid priority <priority>`
     2. `<project>` does not exist: `unknown project <project>`
     3. `<code>` already exists: `duplicate task <code>`
3. `STATUS <code> <new_status>`
   - Updates the status of task `<code>`.
   - Validation order:
     1. `<new_status>` not in `{open, in_progress, done}`: `invalid status <new_status>`
     2. `<code>` does not exist: `unknown task <code>`
4. `DELETE <code>`
   - Deletes task `<code>`.
   - Error if `<code>` does not exist: `unknown task <code>`

### Transaction Batches

- `BATCH` starts a SQLite transaction; `END` ends it.
- Inside a `BATCH`, execute each non-ignored line (`PROJECT`, `TASK`, `STATUS`, `DELETE`) within the open transaction.
- If all statements in the batch succeed when `END` is reached, commit the transaction and print:
  `BATCH COMMITTED <count>`
  where `<count>` is the number of statements executed in the batch.
- If any statement on physical line `<L>` fails (or a disallowed/unknown command appears inside the batch with reason `invalid batch command <cmd>`), roll back the entire SQLite transaction, ignore remaining lines up to and including `END`, and print:
  `BATCH ROLLBACK line <L>: <reason>`

### Query Commands (standalone only)

1. `LIST <project>`
   - If `<project>` does not exist: `ERROR line <L>: unknown project <project>`
   - Query all tasks in `<project>`, ordered by `priority ASC, code ASC`.
   - If none exist, print:
     `LIST <project>: NONE`
   - Otherwise print:
     ```
     LIST <project>:
       <code> [P<priority>] (<status>) <assignee>: <title>
     ```
2. `ASSIGNEE <name>`
   - Query all tasks assigned to `<name>` whose status is **not** `done` (`open` or `in_progress`), ordered by `priority ASC, code ASC`.
   - If none exist, print:
     `ASSIGNEE <name>: NONE`
   - Otherwise print:
     ```
     ASSIGNEE <name>:
       <code> (<project>) [P<priority>] (<status>): <title>
     ```
3. `SUMMARY`
   - Query all projects (including projects with 0 tasks), ordered by `project.name ASC`, counting tasks in each status.
   - If no projects exist, print:
     `SUMMARY: NONE`
   - Otherwise print:
     ```
     SUMMARY:
       <project>: open=<o> in_progress=<i> done=<d> total=<t>
     ```

All inputs have well-formed command syntax (correct argument counts, properly closed `BATCH ... END` blocks).
