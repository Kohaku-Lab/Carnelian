"""Sample inputs and ordinary Python functions."""

import math

from . import case

SUITS = {"S": 4, "H": 3, "D": 2, "C": 1}
DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
GRAVITY = 9.81


@case(2024, 3, 15)
def day_of_year(year: int, month: int, day: int) -> int:
    leap = year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)
    total = sum(DAYS[: month - 1]) + day
    if leap and month > 2:
        total += 1
    return total


@case("name=tea;price=3;name=milk;price=2")
def parse_pairs(text: str) -> dict[str, list[str]]:
    found: dict[str, list[str]] = {}
    for part in text.split(";"):
        key, value = part.split("=")
        if key not in found:
            found[key] = []
        found[key].append(value)
    return found


@case([1, 1, 1, 2, 2, 3])
def run_lengths(xs: list[int]) -> list[tuple[int, int]]:
    out: list[tuple[int, int]] = []
    for x in xs:
        if out and out[-1][0] == x:
            out[-1] = (x, out[-1][1] + 1)
        else:
            out.append((x, 1))
    return out


@case(20.0, 0.8, 0.01)
def fall(height: float, drag: float, dt: float) -> tuple[float, float]:
    speed = 0.0
    t = 0.0
    while height > 0:
        speed += (GRAVITY - drag * speed) * dt
        height -= speed * dt
        t += dt
    return t, speed


@case(["S4", "HA", "D9", "C2"])
def score(cards: list[str]) -> int:
    points = 0
    for card in cards:
        suit, rank = card[0], card[1:]
        value = 11 if rank == "A" else int(rank)
        points += SUITS[suit] * value
    return points


@case([[1, 0, 2], [0, 3, 0]])
def sparse(rows: list[list[int]]) -> dict[tuple[int, int], int]:
    return {(i, j): v for i, row in enumerate(rows) for j, v in enumerate(row) if v != 0}


@case("The quick brown fox. It jumps! Does it?")
def sentences(text: str) -> int:
    return sum(1 for c in text if c in ".!?")


@case([4.0, 1.0, 3.0, 2.0])
def median(xs: list[float]) -> float:
    ordered = sorted(xs)
    middle = len(ordered) // 2
    if len(ordered) % 2 == 1:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) / 2


@case([(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)])
def polygon_area(points: list[tuple[float, float]]) -> float:
    total = 0.0
    for i in range(len(points)):
        x1, y1 = points[i]
        x2, y2 = points[(i + 1) % len(points)]
        total += x1 * y2 - x2 * y1
    return abs(total) / 2


@case(255, 2)
def to_base(n: int, base: int) -> str:
    if n == 0:
        return "0"
    digits: list[str] = []
    while n:
        digits.append("0123456789abcdef"[n % base])
        n //= base
    return "".join(reversed(digits))


@case([10, 9, 2, 5, 3, 7, 101, 18])
def longest_rising(xs: list[int]) -> int:
    best = [1] * len(xs)
    for i in range(len(xs)):
        for j in range(i):
            if xs[j] < xs[i] and best[j] + 1 > best[i]:
                best[i] = best[j] + 1
    return max(best)


@case({"a": ["b", "c"], "b": ["d"], "c": ["d"], "d": []}, "a")
def reachable(graph: dict[str, list[str]], start: str) -> list[str]:
    seen = {start}
    todo = [start]
    while todo:
        here = todo.pop()
        for there in graph[here]:
            if there not in seen:
                seen.add(there)
                todo.append(there)
    return sorted(seen)


@case([1.0, 2.0, 3.0], [2.0, 4.1, 5.9])
def slope(xs: list[float], ys: list[float]) -> float:
    mx = sum(xs) / len(xs)
    my = sum(ys) / len(ys)
    over = sum((x - mx) * (y - my) for x, y in zip(xs, ys))  # noqa: B905
    under = sum((x - mx) ** 2 for x in xs)
    return over / under


@case(52.52, 13.405, 48.857, 2.352)
def distance(lat1: float, lon1: float, lat2: float, lon2: float) -> float:
    a, b = math.radians(lat1), math.radians(lat2)
    half = math.sin((b - a) / 2) ** 2
    half += math.cos(a) * math.cos(b) * math.sin(math.radians(lon2 - lon1) / 2) ** 2
    return 6371.0 * 2 * math.asin(math.sqrt(half))


@case("listen", "silent")
def anagram(a: str, b: str) -> bool:
    return sorted(a.lower()) == sorted(b.lower())


@case([3, 8, 15], 60)
def merge_times(starts: list[int], length: int) -> list[str]:
    return [f"{s:>3}-{s + length:<4}|" for s in starts]


@case([5, 1, 4], [2, 6])
def merged(a: list[int], b: list[int]) -> list[int]:
    a, b = sorted(a), sorted(b)
    out = []
    i = j = 0
    while i < len(a) and j < len(b):
        if a[i] <= b[j]:
            out.append(a[i])
            i += 1
        else:
            out.append(b[j])
            j += 1
    return out + a[i:] + b[j:]


@case("user@example.com")
def valid_email(text: str) -> bool:
    at = text.find("@")
    return at > 0 and "." in text[at + 1 :] and not text.endswith(".") and " " not in text


@case([12, 7, 3, 9], None)
def biggest_below(xs: list[int], limit: int | None) -> int | None:
    best: int | None = None
    for x in xs:
        if limit is not None and x >= limit:
            continue
        if best is None or x > best:
            best = x
    return best


@case([2.0, 4.0, 6.0])
def normal(xs: list[float]) -> list[float]:
    low, high = min(xs), max(xs)
    if high == low:
        return [0.0 for _ in xs]
    return [round((x - low) / (high - low), 3) for x in xs]
