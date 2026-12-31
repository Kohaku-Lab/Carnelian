"""What stops, what is refused, and what is left as it was after that."""

import copy

import m
from m import Box, Gem, P, Ring, Team


def said(name, call):
    try:
        out = call()
    except Exception as error:
        out = f"{type(error).__name__}: {str(error).splitlines()[0]}"
    print(f"{name:<40} {out}")


def hps(all):
    return [p.hp for p in all]


def team(*more):
    t = Team(P(1), Gem(5))
    t.all.extend([P(one) for one in more])
    return t


t = team(2, 3)
said("made by __init__", lambda: (hps(t.all), t.gems[5].n))
p = P(4)
t.add(p)
said("a method took p", lambda: p.hp)
k = P(6)
said("grow", lambda: (t.all[0].grow(k), t.all[0].kids[0].hp))
said("  k", lambda: k.hp)
last = t.all[3]
t.all.pop(0)
said("after pop(0), the last", lambda: last.hp)
x, y = t.all[0], t.all[1]
m.swap(t)
said("after a swap", lambda: x.hp)
said("  and it is there", lambda: hps(t.all))

print("-- all or none")
p, g = P(1), Gem(2)
said("both(p, t.gems[5], 0)", lambda: m.both(p, t.gems[5], 0))
said("both(p, g, 'x')", lambda: m.both(p, g, "x"))
said("  p, g", lambda: (p.hp, g.n))
said("both(p, g, -1)", lambda: m.both(p, g, -1))
said("  p", lambda: p.hp)
p, g = P(1), Gem(2)
said("take_all([p, p], {})", lambda: m.take_all([p, p], {}))
said("take_all([p], {}, p)", lambda: m.take_all([p], {}, p))
said("take_all(t.all, {})", lambda: m.take_all(t.all, {}))
said("take_all([p], {'a': t.gems[5]})", lambda: m.take_all([p], {"a": t.gems[5]}))
said("  p", lambda: p.hp)
said("take_all([p], {'a': g}, P(9))", lambda: m.take_all([p], {"a": g}, P(9)))
said("  g", lambda: g.n)
q = P(3)
q.kids.append(P(4))
said("q.kids[0].kids.append(q)", lambda: q.kids[0].kids.append(q))
said("  q", lambda: (q.hp, len(q.kids)))
b = Box(q)
said("t.add(q), which b has", lambda: t.add(q))
said("t.add(copy.copy(q))", lambda: (t.add(copy.copy(q)), t.all[-1].kids[0].hp)[1])
said("t.all[0] = q, which b has", lambda: t.all.__setitem__(0, q))
said("t.all[9] = P(1)", lambda: t.all.__setitem__(9, P(1)))
said("t.all[0:1] = []", lambda: t.all.__setitem__(slice(0, 1), []))
said("t.all.append(3)", lambda: t.all.append(3))
said("t.all.append(g)", lambda: t.all.append(g))
said("a kind of list", lambda: t.all.extend(type("L", (list,), {})([P(1)])))
said("  as before", lambda: hps(t.all))

print("-- sort")
t = team(3, 2)


def meddles(p):
    if p.hp == 3:
        t.all.pop(0)
        t.all.append(P(9))
    return p.hp


said("sort, whose key changes the list", lambda: t.all.sort(key=meddles))
said("  as the key left it", lambda: hps(t.all))
t.all.sort(key=lambda p: (t.all[0].hp, p.hp))
said("sort, whose key looks at it", lambda: hps(t.all))
said("sort without a key", lambda: t.all.sort())
said("  as before", lambda: hps(t.all))

print("-- arguments")
t = team(2)
m.view_change(t.all[0])
said("mutable view P", lambda: hps(t.all))
t.all[0].kids.append(P(7))
inner, outer = t.all[0].kids[0], t.all[0]
m.view_move(t.all[0])
said("view_move ends what is inside", lambda: inner.hp)
said("  and not the thing", lambda: (outer.hp, len(outer.kids)))
said("bad(t.all[0], t)", lambda: m.bad(t.all[0], t))
said("  as before", lambda: hps(t.all))
m.scale(t.all, 10)
said("scale(t.all)", lambda: hps(t.all))
said("scale([P(1)])", lambda: m.scale([P(1)], 2))
said("names(t.gems), names({})", lambda: m.names(t.gems))
said("maybe(P(3)), maybe(None)", lambda: (m.maybe(P(3)), m.maybe(None)))
said("maybe(t.all[0])", lambda: m.maybe(t.all[0]))
w = P(5)
said("watch([w], Box(w))", lambda: m.watch([w], Box(w)))
said("  w", lambda: w.hp)
said("watch([w], Box(P(1)))", lambda: m.watch([w], Box(P(1))))
said("watch([t.all[0], t.all[0]])", lambda: m.watch([t.all[0], t.all[0]], Box(P(1))))
kept = m.keep_list([w])
kept[0].hp = 8
said("keep_list", lambda: hps(kept))
said("  w", lambda: w.hp)
said("keep_list(t.all)", lambda: m.keep_list(t.all))
o = P(20)
t.all[0].friend = o
t.all[0].hit_with(o)
said("friend, a pointer", lambda: (t.all[0].hp, t.all[0].friend.hp))
said("t.all[0].friend = t.all[1]", lambda: setattr(t.all[0], "friend", t.all[1]))
said("hit_with(itself)", lambda: (t.all[0].hit_with(t.all[0]), t.all[0].hp)[1])

print("-- deeper")
r = Ring([[1], [2, 3]], {"a": [Gem(1)]})
r.rows[1].append(4)
r.words["a"][0].n = 6
row = r.rows[1]
said("rows, words", lambda: (r.rows, r.words["a"][0].n))
r.rows.pop(0)
said("a row that moved", lambda: row.append(1))
said("marks", lambda: r.marks)
said("marks.add", lambda: r.marks.add(2))
r.words["a"] = [g2 := Gem(8)]
g2.n += 1
said("a new list in a dict", lambda: r.words["a"][0].n)
said("deep", lambda: m.deep(t))
said("r.rows = r.rows", lambda: (setattr(r, "rows", r.rows), r.rows)[1])
