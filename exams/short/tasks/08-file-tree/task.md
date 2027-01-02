# Virtual File Tree Manager

Implement a mutable hierarchical file/directory tree that supports creating, resizing, renaming, moving, and deleting nodes, as well as lexicographically ordered pre-order traversal and search.

## Tree & Path Model

- The tree starts with a single root directory `/`.
- Every node is either a **directory** (containing zero or more uniquely named child nodes) or a **file** (storing a non-negative 64-bit integer `size`).
- A **valid segment name** is non-empty, contains no `/` and no whitespace, and is neither `.` nor `..`.
- A **valid path** is either `/` or a sequence of `/`-prefixed valid segment names with no trailing `/` and no empty segments (for example, `/docs/guide.md`).

## Input Format

- Input is UTF-8 text separated by `\n`. Physical line numbers `<L>` are 1-based.
- Blank lines and lines whose first non-whitespace character is `#` are ignored.
- All other lines are split on ASCII whitespace into a command and arguments.
- Mutation commands produce no output on success. Any error prints `ERROR line <L>: ...`, leaves the tree unchanged, and continues to the next line.

## Commands

1. `MKDIR <path>`
   - Creates a new empty directory at `<path>`.
   - Parent directory must exist and be a directory; `<path>` must not already exist.
2. `CREATE <path> <size>`
   - Creates a new file at `<path>` with integer `size >= 0`.
   - Parent directory must exist and be a directory; `<path>` must not already exist.
3. `RESIZE <path> <size>`
   - Sets the size of existing file `<path>` to integer `size >= 0`.
4. `RM <path>`
   - Removes the file or directory (and all its descendants) at `<path>`. Cannot remove `/`.
5. `MV <src> <dst_dir>`
   - Moves the node (or entire subtree) at `<src>` into existing directory `<dst_dir>`, keeping its base name.
   - Cannot move `/`, cannot move a directory into itself or any of its descendants, and `<dst_dir>` must not already contain a child with the same base name (including moving a node into its own current parent).
6. `RENAME <path> <new_name>`
   - Renames node at `<path>` to `<new_name>` within its current parent directory.
   - Cannot rename `/`, and `<new_name>` must not already exist in that parent directory (even if `<new_name>` equals the current name).
7. `TREE <path>`
   - Prints a pre-order traversal rooted at `<path>`, visiting each directory's children in lexicographical order by name.
   - Indent each level by 2 ASCII spaces (`"  " * depth`, with `depth = 0` at `<path>`):
     - If the node is the root `/`: `/ (<total_size>)`
     - If the node is a non-root directory: `<indent><name>/ (<total_size>)`
     - If the node is a file: `<indent><name> (<size>)`
   - `<total_size>` of a directory is the sum of sizes of all files in its subtree (`0` if empty).
8. `FIND <path> <substr>`
   - Traverses the subtree rooted at `<path>` in pre-order (children sorted lexicographically by name).
   - Collects the full path of every visited non-root node whose base name contains `<substr>` as a substring.
   - Prints one full path per line, or `FIND NONE` if no node matches.

## Error Handling

Validate in this exact order per line:

1. Unknown command: `ERROR line <L>: unknown command <cmd>`
2. Wrong argument count: `ERROR line <L>: invalid arguments`
3. Path format check (first path argument, then second path argument for `MV`):
   `ERROR line <L>: invalid path <path>`
4. Segment name format check (`<new_name>` in `RENAME`):
   `ERROR line <L>: invalid name <name>`
5. Size check (`CREATE`, `RESIZE`: must be a base-10 integer `>= 0`):
   `ERROR line <L>: invalid size`
6. Root protection (`MKDIR /`, `CREATE /`, `RM /`, `MV / ...`, `RENAME / ...`):
   `ERROR line <L>: cannot modify root`
   (For `RESIZE /`, `/` is a directory so check step 8 below.)
7. Missing parent or target node (for `MKDIR`/`CREATE`, check each ancestor along the parent path from root downward—if an ancestor is missing, report `not found <ancestor_path>`; if an ancestor is a file, report `not a directory <ancestor_path>`; for `MV`, check `<src>` first then `<dst_dir>`):
   - `ERROR line <L>: not found <path>`
   - `ERROR line <L>: not a directory <path>`
8. Type mismatch:
   - `RESIZE` on a directory: `ERROR line <L>: not a file <path>`
   - `MV` where `<dst_dir>` is a file: `ERROR line <L>: not a directory <dst_dir>`
9. Move cycle check (`MV` where `<dst_dir>` equals `<src>` or is a descendant of `<src>`):
   `ERROR line <L>: cannot move into self`
10. Name collision (`MKDIR`, `CREATE`, `MV`, `RENAME`):
    `ERROR line <L>: already exists <target_path>`
    (where `<target_path>` is the colliding full path, e.g. `/a/b`).
