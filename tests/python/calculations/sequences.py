"""Sample inputs and ordinary Python functions."""

import math

from . import case

VOWELS = "aeiou"
RATES = [0.1, 0.2, 0.3]


@case([3.5, 1.0, 9.25, 4.0], 2)
def moving_average(xs: list[float], width: int) -> list[float]:
    out: list[float] = []
    window = 0.0
    for i, x in enumerate(xs):
        window += x
        if i >= width:
            window -= xs[i - width]
        if i >= width - 1:
            out.append(window / width)
    return out


@case([2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0])
def deviation(xs: list[float]) -> float:
    mean = sum(xs) / len(xs)
    return (sum((x - mean) ** 2 for x in xs) / len(xs)) ** 0.5


@case([7, 1, 5, 3, 6, 4])
def best_trade(prices: list[int]) -> int:
    lowest = prices[0]
    best = 0
    for price in prices[1:]:
        best = max(best, price - lowest)
        lowest = min(lowest, price)
    return best


@case([2, 7, 11, 15], 9)
def two_sum(numbers: list[int], target: int) -> tuple[int, int] | None:
    seen: dict[int, int] = {}
    for i, n in enumerate(numbers):
        if target - n in seen:
            return seen[target - n], i
        seen[n] = i
    return None


@case("the cat and the dog and the bird")
def most_common(text: str) -> str:
    counts: dict[str, int] = {}
    for word in text.split():
        counts[word] = counts.get(word, 0) + 1
    best = ""
    for word, n in counts.items():
        if best == "" or n > counts[best]:
            best = word
    return best


@case("Hello, World", 3)
def caesar(text: str, shift: int) -> str:
    out = ""
    for c in text:
        if "a" <= c <= "z":
            out += chr((ord(c) - ord("a") + shift) % 26 + ord("a"))
        elif "A" <= c <= "Z":
            out += chr((ord(c) - ord("A") + shift) % 26 + ord("A"))
        else:
            out += c
    return out


@case([5, 2, 9, 1, 5, 6])
def bubble(xs: list[int]) -> list[int]:
    out = list(xs)
    n = len(out)
    for i in range(n):
        for j in range(n - 1 - i):
            if out[j] > out[j + 1]:
                out[j], out[j + 1] = out[j + 1], out[j]
    return out


@case(["#..", "##.", "..#"], 4)
def life(rows: list[str], rounds: int) -> int:
    alive = {(y, x) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "#"}
    for _ in range(rounds):
        near: dict[tuple[int, int], int] = {}
        for y, x in alive:
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    if dy != 0 or dx != 0:
                        near[y + dy, x + dx] = near.get((y + dy, x + dx), 0) + 1
        alive = {at for at, n in near.items() if n == 3 or (n == 2 and at in alive)}
    return len(alive)


@case({"tea": 3, "milk": 2}, {"tea": 1.5, "milk": 0.5})
def bill(counts: dict[str, int], prices: dict[str, float]) -> float:
    total = 0.0
    for name, n in counts.items():
        total += n * prices[name]
    return round(total, 2)


@case(97)
def is_prime(n: int) -> bool:
    if n < 2:
        return False
    for d in range(2, int(n**0.5) + 1):  # noqa: SIM110
        if n % d == 0:
            return False
    return True


@case(2024)
def digits(n: int) -> int:
    found = 0
    while n > 0:
        n, last = divmod(n, 10)
        found += last
    return found


@case([[1, 2, 3], [4, 5, 6]])
def column_sums(rows: list[list[int]]) -> list[int]:
    return [sum(column) for column in zip(*rows)]  # noqa: B905


@case([1, 2, 3, 4, 5, 6, 7], 3)
def chunks(xs: list[int], size: int) -> list[list[int]]:
    return [xs[i : i + size] for i in range(0, len(xs), size)]


@case(0.5, 1.2)
def wave(x: float, y: float) -> float:
    return math.sin(x) * math.cos(y) + math.sqrt(x * x + y * y)


@case("a1b22c333")
def numbers_in(text: str) -> list[int]:
    found: list[int] = []
    now = ""
    for c in text + " ":
        if c.isdigit():
            now += c
        elif now:
            found.append(int(now))
            now = ""
    return found


@case([0, 1, 2, 3], [(0, 1), (2, 3), (1, 2)])
def groups(nodes: list[int], edges: list[tuple[int, int]]) -> int:
    parent = {n: n for n in nodes}
    for a, b in edges:
        while parent[a] != a:
            a = parent[a]
        while parent[b] != b:
            b = parent[b]
        parent[a] = b
    return len([n for n in nodes if parent[n] == n])


@case(1000.0, 5)
def invest(money: float, years: int) -> list[float]:
    """What is there after each year, with a rate that depends on the year."""
    found = []
    for year in range(years):
        money *= 1 + RATES[year % len(RATES)]
        found.append(money)
    return found


@case("kayak tea level code")
def palindromes(text: str) -> list[str]:
    return [word for word in text.split() if word == word[::-1] and word[0] not in VOWELS]


@case([3, 0, 6, 1, 5])
def h_index(citations: list[int]) -> int:
    for i, c in enumerate(sorted(citations, reverse=True)):
        if c < i + 1:
            return i
    return len(citations)


@case(12345)
def clock(seconds: int) -> str:
    hours, rest = divmod(seconds, 3600)
    minutes, seconds = divmod(rest, 60)
    return f"{hours:02}:{minutes:02}:{seconds:02}"
