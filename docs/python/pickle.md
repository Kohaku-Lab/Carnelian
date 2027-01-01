# Keep an object, or send it to a process

Values of an enum can stand inside of each other, as in a tree. Python can have 1,000 of them that way, and gets a `RecursionError`
from the 1,001st on. The `repr` of a chain of objects ends there, too, and somewhat
earlier in Python 3.11. [Very deep values](../start/limits.md#very-deep-values)
says more.

`pickle` keeps exported objects and enums, so they can go to the workers of `multiprocessing` or of a data loader:

```py
with ProcessPoolExecutor() as pool:
    print(list(pool.map(shop.count_all, [tea, milk])))
```

Every field comes back as it was, private ones too, and `__init__` does not run again. If two fields hold the same object
or list, they do so again afterwards. Only a `Json` value becomes a copy for each field. On Windows, a new process starts
without your imports, so call `allow_imports()` at the top of the main script.

| What | Python raises |
|---|---|
| a field whose class is not exported | `TypeError` with the name of the field |
| an object right inside of another one, such as `team.players[0]` | `TypeError`. Send `team`, or `copy.copy(...)` of the player |
| an object that leads back to itself | `ValueError` |
| a file from a version of the class with other fields | `TypeError` with both lists of fields |

As always with `pickle`, load only what you trust.

---

[For Python: all pages](README.md)
