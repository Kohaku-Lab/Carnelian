# Composable Log Transformation Pipeline

Implement a configurable text-processing pipeline built from modular transformation stages that share a common interface and can be grouped into reusable named sub-pipelines.

## Input Format

Input is UTF-8 text separated by `\n`, divided into two sections by the first line that is exactly `---`:

1. **Configuration section** (lines before `---`):
   - Physical line numbers `<L>` are 1-based.
   - Blank lines (whitespace-only) and lines whose first non-whitespace character is `#` are ignored.
   - Directives (matched after stripping leading whitespace; trailing whitespace is preserved only inside stage arguments as specified below):
     - `STAGE <spec>` — appends a stage to the current pipeline (main pipeline at top level, or the active `DEFINE` block).
     - `DEFINE <name>` — begins defining a named sub-pipeline `<name>` (non-empty single whitespace-free token). Cannot be nested.
     - `END` — finishes the active `DEFINE` block and registers the sub-pipeline under `<name>`.
     - `USE <name>` — appends the already-defined sub-pipeline `<name>` as a single composite stage to the current pipeline.
2. **Data section** (all lines after the first `---`):
   - Passed verbatim (without trailing `\n`) as a sequence of lines into the main pipeline.

## Stage Specifications

After `STAGE` and one or more ASCII spaces or tabs, let `<spec>` be the remainder of the line. Split `<spec>` at the first ASCII space `' '` into `<kind>` and optional argument `<rest>` (if no space is present, `<kind>` has trailing spaces/tabs stripped and `<rest>` is absent):

1. `trim` (no arguments): strips leading and trailing ASCII spaces `' '` and tabs `'\t'` from each line.
2. `lower` (no arguments): converts ASCII uppercase letters `A`-`Z` to `a`-`z` in each line.
3. `keep <needle>`: keeps only lines containing `<needle>` as a substring (`<needle>` must be non-empty).
4. `drop <needle>`: removes all lines containing `<needle>` as a substring (`<needle>` must be non-empty).
5. `prefix <text>`: prepends `<text>` to each line (`<text>` must be non-empty).
6. `replace <old> => <new>`: replaces all non-overlapping occurrences of `<old>` with `<new>` in each line. Split `<rest>` on the first occurrence of ` => `; `<old>` must be non-empty (`<new>` may be empty).
7. `dedup` (no arguments): removes consecutive duplicate lines, keeping the first occurrence of each run.
8. `number <start>`: prepends `<n>: ` to each line, with `<n>` starting at base-10 integer `<start>` and incrementing by 1 for each line.

For zero-argument stages (`trim`, `lower`, `dedup`), trailing spaces/tabs are ignored; any non-whitespace argument is an error. For `number`, `<rest>` trimmed of spaces/tabs must be a valid base-10 integer.

## Error Handling

Validate the configuration section top to bottom. On the first error, print the exact message and exit without processing data:

1. No `---` line exists anywhere in input:
   `ERROR: missing separator ---`
2. Unknown directive word `<word>` (not `STAGE`, `DEFINE`, `END`, `USE`):
   `ERROR line <L>: unknown directive <word>`
3. `DEFINE` inside an open `DEFINE`:
   `ERROR line <L>: nested DEFINE not allowed`
4. `DEFINE` missing `<name>` or having extra tokens:
   `ERROR line <L>: invalid DEFINE`
5. `DEFINE <name>` where `<name>` is already defined:
   `ERROR line <L>: duplicate pipeline <name>`
6. `END` when not inside a `DEFINE` (or `END` with extra tokens):
   `ERROR line <L>: unexpected END`
7. `USE` missing `<name>` or having extra tokens:
   `ERROR line <L>: invalid USE`
8. `USE <name>` where `<name>` has not been finished by `END` yet:
   `ERROR line <L>: unknown pipeline <name>`
9. `STAGE` with no stage name:
   `ERROR line <L>: invalid stage`
10. Unknown stage `<kind>`:
    `ERROR line <L>: unknown stage <kind>`
11. Valid stage `<kind>` with missing or invalid arguments:
    `ERROR line <L>: invalid arguments for <kind>`
12. `---` reached while a `DEFINE <name>` is still open:
    `ERROR: unclosed DEFINE <name>`

## Output Format

Run the main pipeline's stages in order on the data lines.
- If one or more lines remain, print each surviving line on its own line.
- If zero lines remain, print a single line:
  `(empty)`
