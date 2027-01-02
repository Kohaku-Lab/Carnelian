# Transit Network Route Finder

Implement a directed weighted transit router that maintains a network of stations and routes, supports temporarily closing stations or blocking edges, computes shortest paths, and lists reachable stations within a cost budget.

## Graph Model

- Nodes are identified by non-empty strings without whitespace. Each node is either `open` (default) or `closed`.
- Directed edges `(u, v)` have a non-negative 64-bit integer `weight` and are either `unblocked` (default) or `blocked`.
- A valid route uses only `open` nodes (including start and destination) and `unblocked` edges.

## Input Format

- Input is UTF-8 text separated by `\n`.
- Blank lines and lines whose first non-whitespace character is `#` are ignored.
- Each non-ignored line is a whitespace-separated command.

## Commands

Mutation commands produce no output when they succeed. Query and error lines print to `stdout`.

1. `EDGE <u> <v> <weight>`
   - Adds or updates the directed edge `u -> v` with integer `weight`.
   - If `weight < 0`, do not modify the graph and print:
     `ERROR: negative weight`
   - Otherwise, register `u` and `v` as `open` if they do not already exist (existing nodes keep their open/closed state), set the edge's weight to `weight`, and set the edge to `unblocked`.
2. `CLOSE <node>`
   - Marks `<node>` as `closed`.
   - If `<node>` does not exist: `ERROR: unknown node <node>`
3. `OPEN <node>`
   - Marks `<node>` as `open`.
   - If `<node>` does not exist: `ERROR: unknown node <node>`
4. `BLOCK <u> <v>`
   - Marks edge `u -> v` as `blocked`.
   - If edge `u -> v` does not exist: `ERROR: unknown edge <u> -> <v>`
5. `UNBLOCK <u> <v>`
   - Marks edge `u -> v` as `unblocked`.
   - If edge `u -> v` does not exist: `ERROR: unknown edge <u> -> <v>`
6. `ROUTE <src> <dst>`
   - Check `<src>` exists first, then `<dst>`. If unknown:
     `ERROR: unknown node <name>`
   - If either `<src>` or `<dst>` is `closed`, or no valid path exists:
     `NO ROUTE <src> -> <dst>`
   - Otherwise, find a minimum-cost simple path from `<src>` to `<dst>`.
   - **Tie-breaking**: if multiple paths have the same minimum total cost, choose the lexicographically smallest sequence of node names (comparing element by element as strings).
   - Print:
     `ROUTE <src> -> <dst>: cost=<cost> path=<n1> -> <n2> -> ...`
     (If `<src> == <dst>` and open, `cost=0` and `path=<src>`.)
7. `REACHABLE <src> <max_cost>`
   - If `<src>` does not exist: `ERROR: unknown node <src>`
   - If `<max_cost> < 0`: `ERROR: negative budget`
   - Find all `open` nodes reachable from `<src>` (excluding `<src>` itself) via valid paths with total cost `<= max_cost`.
   - If `<src>` is `closed` or no other nodes are reachable within `max_cost`, print:
     `REACHABLE <src> (<=<max_cost>): NONE`
   - Otherwise, sort reachable nodes by `(min_cost, node_name)` ascending and print:
     `REACHABLE <src> (<=<max_cost>): <n1>(<c1>), <n2>(<c2>), ...`

All path costs fit within signed 64-bit integers.
