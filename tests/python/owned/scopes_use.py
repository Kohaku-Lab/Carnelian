"""Opens and closes what stands right inside of an object."""

from m import Box, Kept, Old, Tx


def said(name, call):
    try:
        out = call()
    except Exception as error:
        out = f"{type(error).__name__}: {error}"
    print(f"{name:<32} {out}")


def used(thing, fails=None):
    with thing as it:
        if fails:
            raise ValueError(fails)
        return getattr(it, "name", it)


box = Box(Tx("lead"), Old(), [Tx("a"), Tx("bad")])
said("a field", lambda: used(box.tx))
said("a field, and it fails", lambda: used(box.tx, "no"))
said("  its log", lambda: box.tx.log)
said("an item", lambda: used(box.all[0]))
said("  its log", lambda: box.all[0].log)
said("an item that cannot close", lambda: used(box.all[1]))
said("  and the body fails too", lambda: used(box.all[1], "no"))
said("  its log", lambda: box.all[1].log)
alone = Tx("alone")
said("one that stands alone", lambda: used(alone))
said("  its log", lambda: alone.log)

with box.tx as it:
    it.name = "changed"
said("the same object", lambda: (box.tx.name, box.tx.log[-1]))
with box.old as old:
    old.n = 5
said("the short __exit__", lambda: box.old.n)
kept = Kept(3)
said("kept, alone", lambda: (used(kept), kept.seen[0].n))
