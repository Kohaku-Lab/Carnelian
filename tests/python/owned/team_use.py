"""Uses every way to what an object owns, with the extension or with plain Python as `m`."""

import copy
import threading

import m
from m import P, Tag, Team


def said(name, call):
    try:
        out = call()
    except Exception as error:
        out = f"{type(error).__name__}: {error}"
    print(f"{name:<44} {out}")


def team():
    return Team(P(1), [P(2), P(3), P(4)], {"a": P(5)}, [1, 2], [])


def hps(all):
    return [p.hp for p in all]


t = team()
t.lead.hp = 10
t.all[0].hp += 5
t.by["a"].hp = 50
said("changes in place", lambda: (t.lead.hp, hps(t.all), t.by["a"].hp))
said("total sees them", t.total)
t.all[0].kids.append(P(9))
t.all[0].kids[0].hp = 90
said("two deep", lambda: t.all[0].kids[0].hp)
said(
    "negative, slice, in, len",
    lambda: (t.all[-1].hp, hps(t.all[1:]), t.all[0] in t.all, len(t.all)),
)
said(
    "sum, max, sorted",
    lambda: (
        sum(p.hp for p in t.all),
        max(t.all, key=lambda p: p.hp).hp,
        hps(sorted(t.all, key=lambda p: -p.hp)),
    ),
)
said("unpacked", lambda: [setattr(x, "hp", 1) or x.hp for x in (lambda a, b, c: (a, b, c))(*t.all)])
for i, p in enumerate(t.all):
    p.hp = i
said("changed in a loop", lambda: hps(t.all))
said("repr", lambda: repr(t))
said(
    "eq",
    lambda: (
        t.all == [P(0, [P(90)]), P(1), P(2)],
        t.all == list(t.all),
        t.lead == P(10),
        t.all != [],
    ),
)

p = q = P(7)
t.lead = p
p.hp = 70
q.hp += 1
said("lead is p", lambda: (t.lead.hp, p.hp))
t.lead = t.lead
said("put where it is", lambda: t.lead.hp)
r = P(8)
t.all.append(r)
r.hp = 80
said("append", lambda: hps(t.all))
t.all.insert(4, s := P(11))
s.hp = 12
said("insert at the end", lambda: hps(t.all))
t.all.extend([a := P(1), b := P(2)])
a.hp, b.hp = 21, 22
t.all += [P(30)]
said("extend, +=", lambda: hps(t.all))
t.all[0] = z = P(100)
z.hp += 1
said("set an item", lambda: hps(t.all))
out = t.all.pop()
out.hp = 31
said("pop gives the thing", lambda: (out.hp, len(t.all)))
t.lead = out
out.hp = 32
said("and it can go on", lambda: t.lead.hp)
t.all.sort(key=lambda p: p.hp, reverse=True)
said("sort", lambda: hps(t.all))
t.all.reverse()
said("reverse", lambda: hps(t.all))
said("index, count", lambda: (t.all.index(P(80)), t.all.count(P(80))))
t.all.remove(P(80))
del t.all[0]
said("remove, del", lambda: hps(t.all))
t.all = [c := P(1), P(2)]
c.hp = 5
said("a new list", lambda: (hps(t.all), c.hp))
t.all.clear()
said("clear", lambda: (len(t.all), bool(t.all)))

t.by["b"] = d = P(6)
d.hp = 60
said("dict set", lambda: {k: v.hp for k, v in t.by.items()})
said(
    "dict get, in, keys",
    lambda: (t.by.get("x"), t.by.get("b").hp, "b" in t.by, list(t.by), list(t.by.keys())),
)
said("dict missing", lambda: t.by["x"])
t.by.update({"c": P(7)}, e=P(8))
t.by |= {"f": P(9)}
said("update", lambda: {k: v.hp for k, v in t.by.items()})
said(
    "dict pop",
    lambda: (
        t.by.pop("c").hp,
        t.by.pop("c", None),
        t.by.popitem()[1].hp,
        t.by.setdefault("g", P(1)).hp,
    ),
)
del t.by["g"]
said("dict eq, repr", lambda: (t.by == {"a": P(50), "b": P(60), "e": P(8)}, repr(t.by)))
t.by = {"n": P(3)}
said("a new dict", lambda: t.by["n"].hp)

t.nums.append(3)
t.nums[0] = 10
said("numbers", lambda: (list(t.nums), sum(t.nums), t.nums == [10, 2, 3], t.nums + [1]))
t.nums.sort()
said("sorted numbers", lambda: list(t.nums))
mate = P(1)
t.mates.append(mate)
t.mates.append(mate)
mate.hp = 2
said("pointers", lambda: hps(t.mates))

g = Tag(1)
o = P(1, [], g)
g.n = 2
said("optional", lambda: (o.tag.n, P(1).tag))
o.tag.n = 3
said("optional changed", lambda: (o.tag.n, g.n))
o.tag = None
said("optional gone", lambda: o.tag)
o.tag = Tag(4)
said("optional again", lambda: o.tag.n)

t = team()
m.hurt(t.lead)
m.hurt(t.all[1])
t.all[2].hit(10)
said("functions change in place", lambda: (t.lead.hp, hps(t.all)))
said(
    "lists as arguments",
    lambda: (m.see(t.all), m.see([P(1), P(2)]), m.count(t.all), m.count([P(1)]), m.see(m.some())),
)
m.drop_first(t)
said("moved by a function", lambda: hps(t.all))
said("handed over", lambda: (m.take(P(3)), m.fresh().hp, m.look(t)))
said("a list from a function", lambda: hps(m.some()))
w = m.some()
w.append(P(4))
t.all = w
w[0].hp = 33
said("and it goes on in a field", lambda: hps(t.all))
said("copies", lambda: (copy.copy(t.lead).hp, hps(copy.deepcopy(t.all)), hps(copy.deepcopy(t).all)))
k = copy.copy(t.all[0])
k.hp = 0
said("a copy is another", lambda: t.all[0].hp)
said("kept by a pointer", lambda: m.keep(P(1))[0].hp)
said("me", lambda: P(6).me().hp)


def work():
    for _ in range(2000):
        t.all[0].hp = 1
        assert t.all[0].hp == 1


threads = [threading.Thread(target=work) for _ in range(4)]
[one.start() for one in threads]
[one.join() for one in threads]
said("threads", lambda: t.all[0].hp)
