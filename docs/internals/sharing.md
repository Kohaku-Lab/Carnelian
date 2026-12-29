# Sharing

In Python, `r.append(a)` puts the list `a` into `r`: one list, seen from two sides. In the Rust that is
made, every variable owns a tree of its own, and `r` gets a copy. Nobody can tell the difference until
one side changes. The check therefore has one question at every change: **can the program still look at
the changed object from somewhere else?** If it can, the program is refused, with a repair.

Two names for one *place* are no question at all. `b = a` and `row = rows[i]` make no variable; the
name means the place (`check/flow/names.rs`), and gets a variable of its own only when the place is
given another value while the name is still used.

## The heap

`check/sharing/` keeps a picture of the objects at each line. Only lists, dicts and objects are in it;
nothing else can change.

- A **node** stands for one object, or for several that the check cannot tell apart.
- Each variable has a set of nodes: what it may be.
- Each node has, for every **step** (a field, or "some item"), a set of nodes: what may be there.
- The **caller** has a set too: everything that came in by a parameter which is not `mutable`.
- `twice` is a set of nodes that may be in two places of one tree, and `often` has the steps that may
  lead to the same object more than once. A node counts as doubled in a tree only if it is in `twice`
  and that very tree has two ways to it.

Where two ways of the program meet, the sets are joined. The body of a loop is read until its end says
nothing new.

## Where nodes come from

| Node | Made by |
|---|---|
| `Given(param, path)` | a parameter, and one node for each path inside of it |
| `Made(site, path, age)` | a list, dict, object, comprehension, slice, sort or call at `site` |
| `Focus(site, of, past)` | one object taken out of those that the node `of` stands for |

**Keys.** A dict has its keys at the step `Key` and its values at `Item`; a set has what it holds at `Item`. So a key that
somebody still has a name for is shared, and the same rules hold for it. A loop over the keys gives them out one by one, and
then nobody else has them: `is_a_key` refuses to change one there, since its dict would not find it any more.

**Age.** An expression is worked out once in each turn of a loop. When a turn begins, every node made
at a site inside of the loop is of the `Past`. So a list that is made in the body and appended to `out` is
another one than those already there. When the loop is over, new and past become one node.

**Meeting.** In

```python
for item in items:
    if item == 0:
        rows.append(row)
        row = []
    else:
        row.append(item)
```

`row` is one list on each of the two ways, and nobody else has it on either. Joined as they are, the sets would say that `row`
may be the old list and that `rows` may have the old list, and lose that never both is so. So where ways meet
(`heap/meeting.rs`), an object that one variable has alone on each of them gets one new name for all, and so does what
is in it and nowhere else. What had this name before is of the `Past`. Any object may get any name that no other has, so
this never lets a shared one pass for an own one. Where a loop begins again, the name belongs to the loop and the
variable, and stays of this turn: it is `Kept` while everything else gets older.

A variable of the turn that no later line looks at has nothing any more (`flow/live.rs`). Otherwise `cells`, which was
put into `row` a line before, would count as somebody who still has it.

A loop in a loop begins again in every turn of the outer one. What its lines made when it ran before is then
`Before` it, and no part of what they make now. With the next turn of the outer loop, `Before` becomes `Past`.

**Focus.** `for row in rows` takes one object after the other. When a turn begins, each node `n` that an
item may be, and each node below it, gets a twin `n'` for the item at hand:

- whoever may have had `n` may have `n'` too, from outside of the items;
- `n'` has the twins of what `n` had, and `n` keeps what it had, because two items do not share, unless
  they are in `twice`.

At the next turn the twins become `past`. When the loop is over, twins and past ones become `n` again.
`pop` takes one object out the same way. The list no longer has the twin, unless something in it may be
there twice.

A twin can be taken out of a twin, and each order of the places in a loop is a name of its own. When a loop leads to
more than `LARGE` objects, only one of the places in earlier turns counts (`Heap::settle`). Then fewer programs are let
through, and none that is wrong. The names of a `case` go the same way as those of a loop: behind the case, what they
took out becomes `n` again.

A path that comes to a type again leads back to the node it had there, which then stands for several. A
node is taken out at each site only once: before a new twin is made, the older one of that site is folded
into what it was taken from. So there are finitely many nodes. Several items that are taken at once
(`zip`) are taken one after the other, and those that are out already count as somebody around.

When nodes are joined into one, a child that two of them had in common goes into `often`: the one node
has two ways to it now. Whether both were in one tree is known already, because `twice` is noted when
something is stored.

## What happens at each line

- `x = value`: the set of `x` is what the value may be.
- A new list, dict or object: a new node that has its parts. A part that is reached from two of them goes
  into `twice`.
- Something is stored in a place of the tree of `x`: the nodes of the place get it. What is in the tree
  already as well as in what is stored goes into `twice`. A field forgets what it had only if the place
  is exactly one node, and that stands for one object.
- A call gives a new tree by its type. If the function gives back something that it was given, everything
  that its arguments reach and that fits by type may be in the result. The same holds for what a function
  stores into something `mutable`. Which functions do so is found from their bodies: they are read again
  until that says nothing new. If the arguments have something in common, that is in `twice`. What was
  lent as `mutable` may have new objects at every step afterwards.
- A comprehension makes its list before the first turn, and adds one element in each.
- `clone(x)` gives a new tree by its type.

- A call changes, in what it was lent, only objects of the types that the function changes. Those are found
  from the bodies too. So a method that only moves a number on does not disturb what the object holds.

## What is not known

Of a `T: Holder` or an `any Holder` nobody knows the fields. It has one step, `Hidden`, to a node that stands for
everything in it. What a method of it gives may be that node, and any step from there leads to it again. So a list that
came from `holder.look()` counts as a part of the holder.

A call of `holder.feed(x)` may run the method of any type that has the trait. It keeps, gives and changes what any of
them does (`Checker::may_run`). Types of other files are not known here, so a trait makes a promise: what the types in
its own file do is all that others may do. An `implement` in another file that keeps or changes more is refused there
(`keeps_word`, `changes_unknown`).

A function that is given to another one gives something new each time, and changes nothing around it. That is
its whole contract, so whoever calls it needs to know nothing else.

`Ordered` does not say that a value never changes, because an object with `__lt__` can. `Key` does.

## When a change is refused

A change of a place that belongs to the variable `x`, with the nodes `N`:

1. `N` has something of the caller.
2. A variable that the program looks at later reaches something in `N`. `x` itself does not count, nor
   does what `x` is an item of: in Rust, an item that changes is a reference into its list.
3. A loop around goes through something in `N` that is still to come, and the body looks at its items.
4. Something on the way to `N` is doubled in the tree of `x`, or of what `x` is an item of.

A `mutable` parameter and `self` are looked at wherever the function ends. `continue` leads to the next
turn, `break` behind the loop.

## What a caller can count on

A function is checked alone, so both sides keep to a contract. The repair is always `clone(...)`.

- What is lent as `mutable` has nothing in common with any other argument, and nothing doubled.
- What a function gives, and each thing it was lent, has nothing doubled.
- They have nothing in common that the function made. What they have in common of what was given is known
  to the caller.

## What Rust asks for besides

These are not about Python, and they look at places instead of nodes (`statements/loops.rs`,
`sharing/line.rs`): a loop that goes through a list itself cannot make it longer or shorter; a loop that
changes its items cannot look at the list; one line cannot change something and look at it at once.
