"""Sample inputs and ordinary Python functions."""

import math

from . import case

PRICES = {"tea": 2.5, "milk": 1.2, "bread": 3.0}
STEPS = [(0, 1), (1, 0), (0, -1), (-1, 0)]
ROMAN = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
]


@case(1994)
def roman(n: int) -> str:
    out = ""
    for value, letters in ROMAN:
        while n >= value:
            out += letters
            n -= value
    return out


@case(["#.#", "...", "#.."], (0, 1), (2, 2))
def shortest_path(maze: list[str], start: tuple[int, int], goal: tuple[int, int]) -> int:
    seen = {start}
    edge = [start]
    steps = 0
    while edge:
        following = []
        for y, x in edge:
            if (y, x) == goal:
                return steps
            for dy, dx in STEPS:
                ny, nx = y + dy, x + dx
                if (
                    0 <= ny < len(maze)
                    and 0 <= nx < len(maze[0])
                    and maze[ny][nx] == "."
                    and (ny, nx) not in seen
                ):
                    seen.add((ny, nx))
                    following.append((ny, nx))
        edge = following
        steps += 1
    return -1


@case(["tea", "milk", "tea"], 0.1)
def checkout(items: list[str], discount: float) -> float:
    total = 0.0
    for item in items:
        if item not in PRICES:
            raise ValueError(f"no price for {item}")
        total += PRICES[item]
    return total * (1 - discount)


@case("3 4 + 2 *")
def postfix(text: str) -> int:
    stack: list[int] = []
    for word in text.split():
        if word in ("+", "-", "*"):
            b = stack.pop()
            a = stack.pop()
            if word == "+":
                stack.append(a + b)
            elif word == "-":
                stack.append(a - b)
            else:
                stack.append(a * b)
        else:
            stack.append(int(word))
    return stack[0]


@case("([]{})")
def balanced(text: str) -> bool:
    pairs = {")": "(", "]": "[", "}": "{"}
    open_: list[str] = []
    for c in text:
        if c in "([{":
            open_.append(c)
        elif c in pairs:  # noqa: SIM102
            if not open_ or open_.pop() != pairs[c]:
                return False
    return not open_


@case([[2.0, 1.0], [1.0, 3.0]], [3.0, 5.0])
def solve(rows: list[list[float]], right: list[float]) -> list[float]:
    n = len(rows)
    a = [row[:] + [right[i]] for i, row in enumerate(rows)]
    for i in range(n):
        for j in range(i + 1, n):
            factor = a[j][i] / a[i][i]
            for k in range(i, n + 1):
                a[j][k] -= factor * a[i][k]
    x = [0.0] * n
    for i in range(n - 1, -1, -1):
        x[i] = (a[i][n] - sum(a[i][k] * x[k] for k in range(i + 1, n))) / a[i][i]
    return x


@case([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 4)
def rotate(xs: list[int], by: int) -> list[int]:
    by %= len(xs)
    return xs[-by:] + xs[:-by]


@case("aaabccd")
def squeeze(text: str) -> str:
    out: list[str] = []
    i = 0
    while i < len(text):
        j = i
        while j < len(text) and text[j] == text[i]:
            j += 1
        out.append(text[i] + (str(j - i) if j - i > 1 else ""))
        i = j
    return "".join(out)


@case([("ann", 31), ("bo", 25), ("cy", 31)])
def by_age(people: list[tuple[str, int]]) -> dict[int, list[str]]:
    found: dict[int, list[str]] = {}
    for name, age in people:
        found.setdefault(age, []).append(name)
    return found


@case([("ann", 31), ("bo", 25), ("cy", 31)])
def oldest_first(people: list[tuple[str, int]]) -> list[str]:
    return [name for name, age in sorted(people, key=lambda one: (-one[1], one[0]))]


@case(10, 3)
def binomial(n: int, k: int) -> int:
    row = [1]
    for _ in range(n):
        row = [1] + [row[i] + row[i + 1] for i in range(len(row) - 1)] + [1]
    return row[k]


def clamp(x: float, low: float, high: float) -> float:
    return max(low, min(high, x))


@case([0.2, 1.7, -0.5], 2.0)
def brighten(pixels: list[float], by: float) -> list[float]:
    return [clamp(p * by, 0.0, 1.0) for p in pixels]


@case(0.001)
def golden(close: float) -> float:
    low, high = 0.0, 4.0
    ratio = (math.sqrt(5) - 1) / 2
    while high - low > close:
        a = high - ratio * (high - low)
        b = low + ratio * (high - low)
        if (a - 2) ** 2 < (b - 2) ** 2:
            high = b
        else:
            low = a
    return (low + high) / 2


@case("to be or not to be", "be")
def positions(text: str, word: str) -> list[int]:
    found = []
    at = text.find(word)
    while at != -1:
        found.append(at)
        at = text.find(word, at + 1)
    return found


@case([1, 2, 3], [2, 3, 4])
def shared(a: list[int], b: list[int]) -> tuple[list[int], int]:
    both = set(a) & set(b)
    return sorted(both), len(set(a) | set(b))


@case(6)
def spiral(n: int) -> list[list[int]]:
    grid = [[0] * n for _ in range(n)]
    y = x = turn = 0
    for value in range(1, n * n + 1):
        grid[y][x] = value
        dy, dx = STEPS[turn]
        ny, nx = y + dy, x + dx
        if not (0 <= ny < n and 0 <= nx < n) or grid[ny][nx] != 0:
            turn = (turn + 1) % 4
            dy, dx = STEPS[turn]
        y, x = y + dy, x + dx
    return grid


@case([3, 1, 2], -1)
def checked_mean(xs: list[int], default: float) -> float:
    if not xs:
        return default
    if any(x < 0 for x in xs):
        raise ValueError("negative")
    return sum(xs) / len(xs)


@case("2024-03-15 12:30 tea 3\n2024-03-15 12:45 milk 1\n2024-03-16 09:00 tea 2")
def sales(log: str) -> dict[str, int]:
    found: dict[str, int] = {}
    for line in log.splitlines():
        _, _, name, count = line.split()
        found[name] = found.get(name, 0) + int(count)
    return dict(sorted(found.items()))


@case(12, 18, 24)
def lcm3(a: int, b: int, c: int) -> int:
    return math.lcm(math.lcm(a, b), c) // math.gcd(a, b)


@case([5.0, 3.0, 8.0, 1.0], 2)
def top(xs: list[float], n: int) -> list[tuple[int, float]]:
    ranked = sorted(enumerate(xs), key=lambda pair: pair[1], reverse=True)
    return ranked[:n]
