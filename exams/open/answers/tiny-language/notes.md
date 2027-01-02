# Carnelian Notes (Pebble Interpreter)

Notes taken while implementing the Pebble interpreter in Carnelian (`carnelian 0.0.1`).

## Compiler Rejections & Surprises

### 1. Conservative alias analysis links unrelated types across `mutable self` calls
- **Snippet** (`src/compiler.crn`):
  ```python
  def compile_program(stmts: list[Stmt]) -> CompiledProgram raise PebbleError:
      compiler = Compiler()
      ...
      compiler.analyze_block(stmts, scopes, main_fid, None) or raise
      ...
      main_proto = compiler.protos[0]
      compiler.emit_block(stmts, main_proto, fn_stack)
  ```
- **Compiler message**:
  ```
  src/compiler.crn:599:5: type: `compiler` may be in `stmts`, which belongs to the caller, who would see the change
      = say so in the first line: mutable stmts: list[Stmt]
      = change one of your own:   own = clone(compiler)
  src/compiler.crn:599:5: type: `main_proto` may be in `stmts`, which belongs to the caller, who would see the change
  ```
  Even after changing `stmts` to `view list[Stmt]` in both `compile_program` and the helper methods, the exact same error remained.
- **Fix used**: Changed `compile_program` parameter to `stmts: own list[Stmt]` (which also fits here since the AST is consumed).
- **Verdict**: **Compiler shouldn't reject.** `Compiler` and `FuncProto` cannot possibly live inside `list[Stmt]` (disjoint types), and `view list[Stmt]` cannot be retained in `compiler` and is never mutated.

### 2. `exit_now(1)` is not recognized as diverging control flow
- **Snippet** (`src/pebble.crn`):
  ```python
  try:
      source = read_text(path)
  except IoError as err:
      eprint(f"error reading '{path}': {err}")
      exit_now(1)
  try:
      run_source(source)
  ```
- **Compiler message**:
  ```
  src/pebble.crn:32:20: type: `source` has a value only on some of the ways that lead here
      = give it one before: source = ...
  ```
- **Fix used**: Added an explicit `return` right after `exit_now(1)`.
- **Verdict**: **Compiler shouldn't reject.** `exit_now` terminates the process unconditionally, so `source` is definitely initialized on every path that reaches line 32.

### 3. `[Value.Null] * n` rejected on an enum containing shared variants
- **Snippet** (`src/vm.crn`):
  ```python
  stack: list[Value] = [Value.Null] * (main_proto.num_locals + 1)
  ```
- **Compiler message**:
  ```
  src/vm.crn:243:26: type: every item would be one and the same
      = make each of them anew: [... for _ in range(n)]
  ```
- **Fix used**: Changed to `[Value.Null for _ in range(main_proto.num_locals + 1)]`.
- **Verdict**: **Compiler shouldn't reject for unit/immutable enum variants.** While `Value` has variants wrapping mutable classes (`PebbleList`, `ClosureObj`), `Value.Null` is a unit variant with no mutable interior, so repeating it cannot alias anything. (Understandable conservative type-level rule, and the `=` fix hint was immediately clear.)

### 4. Codegen bug: `cannot find value stack_ in this scope` after silent `carnelian check`
- **Snippet** (`src/vm.crn`):
  Inside `call_builtin(..., mutable stack: list[Value], ...)`, a `match builtin_id:` (and also an `if / elif` chain) had one branch `match stack[base]:` followed by later branches indexing `stack[base]` directly inside `match stack[base]:` or `return Value.Str(format_value(stack[base]))`.
- **Compiler message**: `carnelian check` reported zero errors, then `carnelian cargo build` failed in generated Rust:
  ```
  src/vm.crn:166:13: rust: cannot find value `stack_` in this scope: not found in this scope
  ```
  Inspecting `carnelian build src/vm.crn` showed that in the `case 1` block (`'way4`), Carnelian emitted `let stack = stack.borrow();` scoped inside `'way4`, and then in subsequent sibling branches (`'way9`, etc.) emitted references to `stack_` as if `stack` had been shadowed in the outer scope.
- **Fix used**: Bound `arg0 = stack[base]` (and `arg1_v = stack[base + 1]`) to local variables in each branch before matching or passing to functions.
- **Verdict**: **Carnelian codegen bug.** Valid Carnelian code passed `carnelian check` cleanly and generated uncompilable Rust.

## Performance & Codegen Observations

- **`match` on `int` vs `enum`**: `match op:` where `op: int` generated a 43-branch `if op == 0 { ... } else if op == 1 { ... }` chain in Rust, whereas switching `op` to a unit `enum Op:` generated a real Rust `match &op { ... }` jump table.
- **`mutable stack: view list[Value]`**: Changing `call_builtin`'s parameter from `mutable stack: list[Value]` to `mutable stack: view list[Value]` allowed Carnelian to keep `stack` in `run_program` as an unboxed `Vec<Value>` instead of `crn::Shared<Vec<Value>>`, removing `RefCell` borrows from every stack operation.
- **`carnelian explain` was genuinely useful**: It immediately flagged `match cells[a1].value:` / `match upvalues[a1].value:` copying `Value` on every cell/upvalue assignment just to test for `Value.Uninit`; replacing `Value.Uninit` with a `Cell.initialized: bool` field eliminated those copies.

## Documentation Gaps / Misleading Points

- **`Cargo.toml` features for `own`**: `docs/rust/cargo-project.md` says "Programs that keep data in place with `own` need `features = ["own"]`", yet `own list[Stmt]` compiled without adding `features = ["own"]` to `Cargo.toml`. It would help to clarify which `own` forms require that Cargo feature (e.g., `list[own T]` / `own` fields vs `own` parameters).
- **`exit_now` control flow**: `agents.md` lists `exit_now(code)` under `std.env` without noting that the compiler does not treat it as diverging (so a trailing `return` is needed after `exit_now` when variables are initialized only on the non-exiting branch).
- **`env.sh` PATH on Windows**: `env.sh` uses MSYS2/Git Bash paths (`/d/...`), which requires Git Bash rather than w64devkit `bash` or PowerShell; worth keeping in mind on Windows hosts with multiple `bash.exe` binaries in `PATH`.
