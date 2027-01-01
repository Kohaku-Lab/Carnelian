# Numeric arrays

A function that reads a list of numbers can also read a NumPy array, an `array.array` or a
`memoryview` without copying its elements. To change the array in place, use a mutable view:

```crn
export total, scale to python


def total(xs: list[float]) -> float:
    return sum(xs)


def scale(mutable xs: view list[float], factor: float):
    for i in range(len(xs)):
        xs[i] *= factor
```

```py
from array import array

xs = array('d', [1.0, 2.0])
scale(xs, 2.0)
print(total(xs))  # 6.0
```

Use Python 3.11 or later. The array must be one-dimensional, C-contiguous, aligned and in native
byte order. Match the element type exactly: `float` takes float64, `int` takes signed int64,
and `f32` takes float32. Use `np.ascontiguousarray(xs)` for a strided array and `xs.astype(...)`
for another dtype. The call does not silently convert an incompatible array.

**Until the call returns, other threads must not change the array. If the function changes it,
other threads must not even read it.** This includes every view and mapping of the same memory.
The GIL cannot prevent this: NumPy can release it during a calculation. If you cannot exclude
other accesses during the call, make a separate copy with `xs.copy()` before passing it in.
This restriction is for arrays, not Python lists.

Two reads may overlap. If one argument changes an array, it needs writable storage and its byte
range must not overlap another array argument (`ValueError`). Changes made before an error remain.
A function that may resize a view, or that cannot rule out calling Python while borrowing it,
rejects an array **before** running its body (`TypeError`). Pass a list instead. A plain
`mutable xs: list[float]` requires a list too. Lists can still grow and changes are written back.

The array path keeps the GIL. Omit `release_gil=True` on a function that can borrow an array.
An `own` parameter or a list that the function keeps after returning needs independent storage;
`carnelian explain` reports the copy. A returned list is a Python list, not an array. Use `bytes`
instead of `list[u8]` as a return type.

This array entry is for top-level numeric list arguments of exported functions. An explicit
argument is checked even if the parameter has a default. Methods take lists instead. The generated
`.pyi` shows the ordinary `Sequence` or `list` form: those annotations cannot express the buffer's
format, layout or write permissions.

---

[For Python: all pages](README.md)
