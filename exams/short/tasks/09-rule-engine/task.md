# Event Rule Engine

Implement a dynamic event rule engine that compiles rule definitions into stored predicates and actions, evaluates incoming events against enabled rules in priority order, and tracks rule hit counts.

## Input Format

- Input is UTF-8 text separated by `\n`. Physical line numbers `<L>` are 1-based.
- Blank lines and lines whose first non-whitespace character is `#` are ignored.
- All other lines are split on ASCII whitespace into tokens.
- Errors print `ERROR line <L>: ...`, leave state unchanged, and continue processing.

## Commands

1. `RULE <name> <priority> <event_type> WHEN <field> <op> <value> THEN <action> <arg>`
   - Must have exactly 11 tokens with literal keywords `WHEN` at position 4 and `THEN` at position 8 (0-based).
   - `<name>`: unique rule name.
   - `<priority>`: 64-bit integer (lower numbers run earlier; ties are broken by registration order).
   - `<event_type>`: exact event type string, or `*` to match all event types.
   - `<op>`:
     - Numeric operators: `>`, `>=`, `<`, `<=`. `<value>` must be a valid base-10 integer. When evaluated, the predicate parses the event's `<field>` value as a base-10 integer; if `<field>` is missing or not a valid integer, the predicate returns `false`.
     - String operators: `==`, `!=`, `contains`, `prefix`. If `<field>` is missing from the event, all four operators (including `!=`) return `false`. Otherwise they compare strings: exact equality, inequality, substring containment (`value in field_val`), or prefix match (`field_val.startswith(value)`).
   - `<action>`:
     - `ALERT <label>`: appends `<name>:<label>` to the event's alerts list.
     - `TAG <tag>`: adds `<tag>` to the event's set of tags.
     - `SCORE <delta>`: adds base-10 integer `<delta>` to the event's score (which starts at `0`).
   - Newly registered rules start `enabled = true` and `hits = 0`.
2. `DISABLE <name>`
   - Marks existing rule `<name>` disabled.
3. `ENABLE <name>`
   - Marks existing rule `<name>` enabled.
4. `REMOVE <name>`
   - Permanently deletes existing rule `<name>` from the engine (so it no longer runs or appears in `STATS`; its name may be registered again later with a new registration order).
5. `EVENT <id> <event_type> [k=v ...]`
   - Evaluates an event with identifier `<id>`, type `<event_type>`, and zero or more `key=value` tokens.
   - Each `key=value` token is split on the first `=`; `key` must be non-empty (empty `value` is allowed). If the same key appears multiple times in one event, the last value wins.
   - Select all currently enabled rules whose `<event_type>` equals the event's type or `*`.
   - Execute matching rules in ascending `(priority, registration_order)` order. For each rule whose predicate returns `true`, increment that rule's `hits` by 1 and execute its action.
   - Print one line:
     `EVENT <id> score=<score> tags=[<t1>,<t2>,...] alerts=[<a1>,<a2>,...]`
     where `tags` are sorted lexicographically (unique, comma-separated without spaces) and `alerts` are in firing order (comma-separated without spaces).
6. `STATS`
   - Prints all currently registered rules in ascending registration order:
     `RULE <name> enabled=<true|false> hits=<n>`
   - If no rules are currently registered, prints:
     `STATS NONE`

## Error Handling

Validate in this exact order:

1. Unknown command: `ERROR line <L>: unknown command <cmd>`
2. Wrong token count or missing `WHEN`/`THEN` keywords (for `RULE`, token count != 11 or `tokens[4] != "WHEN"` or `tokens[8] != "THEN"`; for `DISABLE`/`ENABLE`/`REMOVE`, count != 2; for `STATS`, count != 1; for `EVENT`, count < 3):
   `ERROR line <L>: invalid syntax`
3. For `RULE`:
   - `<name>` already registered: `ERROR line <L>: duplicate rule <name>`
   - `<priority>` is not a valid base-10 integer: `ERROR line <L>: invalid integer`
   - `<op>` not in `{==, !=, contains, prefix, >, >=, <, <=}`: `ERROR line <L>: invalid operator <op>`
   - `<op>` is numeric and `<value>` is not a valid base-10 integer: `ERROR line <L>: invalid integer`
   - `<action>` not in `{ALERT, TAG, SCORE}`: `ERROR line <L>: invalid action <action>`
   - `<action>` is `SCORE` and `<arg>` is not a valid base-10 integer: `ERROR line <L>: invalid integer`
4. For `DISABLE`, `ENABLE`, `REMOVE`:
   - `<name>` not registered: `ERROR line <L>: unknown rule <name>`
5. For `EVENT`:
   - Any field token missing `=` or having an empty key (checked left to right; if invalid, no rules are executed):
     `ERROR line <L>: invalid field <token>`
