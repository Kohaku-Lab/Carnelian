"""Sample inputs and ordinary Python functions."""

import math

from . import case

KEYS = {"2": "abc", "3": "def", "4": "ghi"}
WEIGHTS = [7, 9, 10, 5, 8, 4, 2]
LIMIT = 1_000_000_007


@case("23")
def phone_words(digits: str) -> list[str]:
    words = [""]
    for d in digits:
        words = [word + letter for word in words for letter in KEYS[d]]
    return words


@case([[1, 3], [2, 6], [8, 10], [9, 12]])
def merge_ranges(ranges: list[list[int]]) -> list[list[int]]:
    out: list[list[int]] = []
    for low, high in sorted(ranges):
        if out and low <= out[-1][1]:
            out[-1][1] = max(out[-1][1], high)
        else:
            out.append([low, high])
    return out


@case(3, 200, LIMIT)
def power_mod(base: int, times: int, mod: int) -> int:
    found = 1
    base %= mod
    while times > 0:
        if times & 1:
            found = found * base % mod
        base = base * base % mod
        times >>= 1
    return found


@case([22.5, 19.0, 25.5, 30.0, 18.5])
def warmest_stretch(temps: list[float]) -> tuple[int, int, float]:
    best = (0, 0, float("-inf"))
    for i in range(len(temps)):
        for j in range(i + 1, len(temps) + 1):
            mean = sum(temps[i:j]) / (j - i)
            if j - i >= 2 and mean > best[2]:
                best = (i, j, mean)
    return best


@case("sku,qty\na,3\nb,x\na,4\n")
def read_stock(text: str) -> tuple[dict[str, int], list[str]]:
    stock: dict[str, int] = {}
    bad: list[str] = []
    for number, line in enumerate(text.strip().split("\n")[1:], start=2):
        sku, qty = line.split(",")
        if qty.isdigit():
            stock[sku] = stock.get(sku, 0) + int(qty)
        else:
            bad.append(f"line {number}: {line!r}")
    return stock, bad


@case([1, 5, 6, 9], 11)
def fewest_coins(coins: list[int], amount: int) -> int:
    best = [0] + [amount + 1] * amount
    for have in range(1, amount + 1):
        for coin in coins:
            if coin <= have:
                best[have] = min(best[have], best[have - coin] + 1)
    return best[amount] if best[amount] <= amount else -1


@case("1234567")
def check_digit(number: str) -> str:
    total = sum(int(c) * w for c, w in zip(number, WEIGHTS))  # noqa: B905
    rest = 11 - total % 11
    return number + ("X" if rest == 10 else str(rest % 11))


@case([[5, 3], [1, 9], [4, 4]])
def nearest_pair(points: list[list[int]]) -> float:
    best = math.inf
    for i, a in enumerate(points):
        for b in points[i + 1 :]:
            best = min(best, math.hypot(a[0] - b[0], a[1] - b[1]))
    return best


@case("a man a plan a canal")
def title(text: str) -> str:
    small = {"a", "an", "the", "of"}
    words = text.split()
    return " ".join(
        w if w in small and i > 0 else w[0].upper() + w[1:] for i, w in enumerate(words)
    )


@case([4, 2, 7, 1, 9, 3], 3)
def smallest(xs: list[int], n: int) -> list[int]:
    kept: list[int] = []
    for x in xs:
        at = len(kept)
        while at > 0 and kept[at - 1] > x:
            at -= 1
        kept.insert(at, x)
        if len(kept) > n:
            kept.pop()
    return kept


@case("wet wet dry wet dry dry")
def chances(text: str) -> dict[str, dict[str, float]]:
    days = text.split()
    counts: dict[str, dict[str, int]] = {}
    for now, then in zip(days, days[1:]):  # noqa: B905
        counts.setdefault(now, {})
        counts[now][then] = counts[now].get(then, 0) + 1
    return {
        now: {then: n / sum(row.values()) for then, n in row.items()} for now, row in counts.items()
    }


@case(5)
def pascal(rows: int) -> str:
    lines = []
    row = [1]
    for _ in range(rows):
        lines.append(" ".join(str(n) for n in row).center(20).rstrip())
        row = [a + b for a, b in zip([0] + row, row + [0])]  # noqa: B905
    return "\n".join(lines)


@case([True, False, True, True])
def longest_streak(days: list[bool]) -> int:
    best = now = 0
    for done in days:
        now = now + 1 if done else 0
        best = max(best, now)
    return best


@case(0.5, 30)
def simulate(rate: float, steps: int) -> list[tuple[float, float]]:
    prey, hunters = 10.0, 5.0
    out = []
    for step in range(steps):
        prey, hunters = (
            prey + rate * prey * (1 - prey / 50) - 0.02 * prey * hunters,
            hunters * 0.9 + 0.01 * prey * hunters,
        )
        if step % 10 == 0:
            out.append((round(prey, 4), round(hunters, 4)))
    return out


@case([1, 2, 3, 4], [True, False, True, False])
def split_by(xs: list[int], keep: list[bool]) -> tuple[list[int], list[int]]:
    yes = [x for x, k in zip(xs, keep) if k]  # noqa: B905
    no = [x for x, k in zip(xs, keep) if not k]  # noqa: B905
    return yes, no


@case("kitten", "sitting")
def common(a: str, b: str) -> str:
    sizes = [[0] * (len(b) + 1) for _ in range(len(a) + 1)]
    for i, x in enumerate(a):
        for j, y in enumerate(b):
            sizes[i + 1][j + 1] = (
                sizes[i][j] + 1 if x == y else max(sizes[i][j + 1], sizes[i + 1][j])
            )
    out, i, j = "", len(a), len(b)
    while i and j:
        if a[i - 1] == b[j - 1]:
            out = a[i - 1] + out
            i, j = i - 1, j - 1
        elif sizes[i - 1][j] >= sizes[i][j - 1]:
            i -= 1
        else:
            j -= 1
    return out


@case({"ann": 3, "bo": 9, "cy": 5})
def podium(points: dict[str, int]) -> list[str]:
    names = sorted(points, key=lambda name: points[name], reverse=True)
    return [f"{place}. {name} ({points[name]})" for place, name in enumerate(names[:3], 1)]


@case(["b2", "a10", "a9", "b1"])
def natural_order(names: list[str]) -> list[str]:
    return sorted(names, key=lambda name: (name[0], int(name[1:])))


@case(28)
def divisors(n: int) -> tuple[list[int], bool]:
    low, high = [], []
    d = 1
    while d * d <= n:
        if n % d == 0:
            low.append(d)
            if d != n // d:
                high.append(n // d)
        d += 1
    found = low + high[::-1]
    return found, sum(found) == 2 * n


@case("the rain in spain", "ai")
def highlight(text: str, part: str) -> str:
    if part == "":
        raise ValueError("nothing to look for")
    return f"[{text.count(part)}] " + text.replace(part, f"*{part}*")
