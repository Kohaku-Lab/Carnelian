"""Runs the 30 everyday benchmarks in CPython 3.13 and Carnelian (`run --release`).

python tests/speed/daily.py [ROUNDS]
"""

import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRN = HERE / "daily.crn"


@dataclass
class Item:
    name: str
    score: int
    weight: float

    def step(self, delta: int) -> None:
        self.score += delta
        self.weight += 0.25

    def value(self) -> float:
        return self.score * self.weight


def bench_str_concat() -> int:
    out = ""
    for _ in range(1_000_000):
        out += "abcde"
    return len(out)


def bench_str_slice() -> int:
    text = "abcdefghijklmnopqrstuvwxyz0123456789" * 400
    total = 0
    for i in range(100_000):
        start = (i * 7) % 10_000
        part = text[start : start + 50]
        total += len(part)
    return total


def bench_str_split_join() -> int:
    line = ",".join([f"field{i}" for i in range(50)])
    total = 0
    for _ in range(150_000):
        parts = line.split(",")
        joined = "|".join(parts)
        total += len(joined)
    return total


def bench_str_replace() -> int:
    text = "the quick brown fox jumps over the lazy dog " * 200
    total = 0
    for _ in range(60_000):
        out = text.replace("the", "THE")
        total += len(out)
    return total


def bench_str_index_walk() -> int:
    text = "abcdefghijklmnopqrstuvwxyz0123456789" * 300
    n = len(text)
    hits = 0
    for _ in range(40):
        for i in range(n):
            if text[i] == "z":
                hits += 1
    return hits


def bench_str_for_chars() -> int:
    text = "abcdefghijklmnopqrstuvwxyz0123456789" * 300
    hits = 0
    for _ in range(1_200):
        for ch in text:
            if ch == "z":
                hits += 1
    return hits


def bench_str_fstring() -> int:
    total = 0
    for i in range(800_000):
        line = f"user=alice id={i} score={i * 0.25:.2f}"
        total += len(line)
    return total


def bench_str_case() -> int:
    text = "The Quick Brown Fox Jumps Over The Lazy Dog 12345 " * 200
    total = 0
    for _ in range(45_000):
        a = text.lower()
        b = a.upper()
        total += len(b)
    return total


def bench_list_append() -> int:
    total = 0
    for _ in range(50):
        xs: list[int] = []
        for i in range(150_000):
            xs.append(i)
        total += len(xs) + xs[-1]
    return total


def bench_list_sort_int() -> int:
    base = [(i * 1_103_515_245 + 12345) % 1_000_003 for i in range(200_000)]
    total = 0
    for _ in range(15):
        xs = base.copy()
        xs.sort()
        total += xs[0] + xs[-1]
    return total


def bench_list_sort_key() -> int:
    items = [Item(f"item{i}", (i * 7919) % 100_000, float(i)) for i in range(80_000)]
    total = 0
    for _ in range(12):
        ordered = sorted(items, key=lambda item: item.score)
        total += ordered[0].score + ordered[-1].score
    return total


def bench_list_slice() -> int:
    xs = [i for i in range(10_000)]
    total = 0
    for i in range(600_000):
        start = (i * 13) % 9_000
        part = xs[start : start + 200]
        total += len(part) + part[0]
    return total


def bench_list_comp() -> int:
    xs = [i for i in range(200_000)]
    total = 0
    for _ in range(30):
        ys = [x * 3 + 1 for x in xs if x % 2 == 0]
        total += len(ys) + ys[-1]
    return total


def bench_list_in() -> int:
    words = [f"word_{i}" for i in range(1_000)]
    queries = [f"word_{(i * 37) % 1_200}" for i in range(60_000)]
    hits = 0
    for q in queries:
        if q in words:
            hits += 1
    return hits


def bench_dict_str_rw() -> int:
    keys = [f"key_{i}" for i in range(50_000)]
    d: dict[str, int] = {}
    total = 0
    for _ in range(25):
        d.clear()
        for i, k in enumerate(keys):
            d[k] = i
        total = 0
        for k in keys:
            total += d.get(k, 0)
    return total


def bench_dict_int_rw() -> int:
    d: dict[int, int] = {}
    total = 0
    for _ in range(15):
        d.clear()
        for i in range(150_000):
            d[i] = i * 2
        for i in range(150_000):
            total += d.get(i, 0)
    return total


def bench_dict_count() -> int:
    words = [f"tok_{i % 2_000}" for i in range(300_000)]
    counts: dict[str, int] = {}
    for _ in range(8):
        counts.clear()
        for w in words:
            counts[w] = counts.get(w, 0) + 1
    return len(counts) + counts["tok_0"]


def bench_dict_group() -> int:
    words = [f"tok_{i % 2_000}" for i in range(200_000)]
    groups: dict[str, list[str]] = {}
    for _ in range(8):
        groups.clear()
        for w in words:
            groups.setdefault(w, []).append(w)
    return len(groups) + len(groups["tok_0"])


def bench_set_ops() -> int:
    a = {f"item_{i}" for i in range(40_000)}
    b = {f"item_{i}" for i in range(20_000, 60_000)}
    total = 0
    for _ in range(40):
        both = a & b
        only = a - b
        total += len(both) + len(only)
        if "item_25000" in both:
            total += 1
    return total


def bench_class_create() -> int:
    total = 0
    for _ in range(12):
        items = [Item("alpha", i, 1.5) for i in range(100_000)]
        total += len(items) + items[-1].score
    return total


def bench_class_mutate() -> int:
    items = [Item("alpha", i, 1.0) for i in range(50_000)]
    for _ in range(80):
        for item in items:
            item.score += 1
            item.weight += 0.5
    return items[0].score + items[-1].score


def bench_class_method() -> int:
    items = [Item("alpha", i, 1.0) for i in range(50_000)]
    acc = 0.0
    for _ in range(40):
        for item in items:
            item.step(1)
            acc += item.value()
    return int(acc) % 1_000_000_007


def bench_io_read_lines(path: str) -> int:
    total = 0
    for _ in range(35):
        with open(path, encoding="utf-8") as f:
            for line in f:
                total += len(line)
    return total


def bench_io_read_whole(path: str) -> int:
    total = 0
    for _ in range(80):
        text = Path(path).read_text(encoding="utf-8")
        total += len(text)
    return total


def bench_io_write_small(path: str) -> int:
    total = 0
    for _ in range(30):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            for _ in range(50_000):
                f.write("row,value,12345\n")
                total += 1
    return total


def bench_print_many() -> int:
    n = 250_000
    for i in range(n):
        print(i, "item")
    return n


def fib(n: int) -> int:
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)


def bench_recursion_fib() -> int:
    return fib(32)


def bench_float_loop() -> int:
    acc = 0.0
    for i in range(3_000_000):
        x = (i % 1000) * 0.001 + 1.0
        acc += (x * x + 0.5) / (x + 1.0)
    return int(acc * 100.0)


def bench_bytes_ops() -> int:
    data = b"alpha,beta,gamma,delta,epsilon,zeta,eta,theta," * 500
    total = 0
    for _ in range(3_500):
        replaced = data.replace(b"gamma", b"GAMMA")
        pos = replaced.find(b"GAMMA")
        parts = replaced.split(b",")
        total += pos + len(parts)
    return total


def bench_bytes_build() -> int:
    nums = [i % 256 for i in range(40_000)]
    total = 0
    for _ in range(800):
        raw = bytes(nums)
        out = b""
        for j in range(100):
            out += raw[j * 10 : j * 10 + 10]
        total += len(out) + raw[-1]
    return total


def run_python_round(io_read_path: str, io_write_path: str) -> dict[str, tuple[float, int]]:
    cases = [
        ("str_concat", bench_str_concat),
        ("str_slice", bench_str_slice),
        ("str_split_join", bench_str_split_join),
        ("str_replace", bench_str_replace),
        ("str_index_walk", bench_str_index_walk),
        ("str_for_chars", bench_str_for_chars),
        ("str_fstring", bench_str_fstring),
        ("str_case", bench_str_case),
        ("list_append", bench_list_append),
        ("list_sort_int", bench_list_sort_int),
        ("list_sort_key", bench_list_sort_key),
        ("list_slice", bench_list_slice),
        ("list_comp", bench_list_comp),
        ("list_in", bench_list_in),
        ("dict_str_rw", bench_dict_str_rw),
        ("dict_int_rw", bench_dict_int_rw),
        ("dict_count", bench_dict_count),
        ("dict_group", bench_dict_group),
        ("set_ops", bench_set_ops),
        ("class_create", bench_class_create),
        ("class_mutate", bench_class_mutate),
        ("class_method", bench_class_method),
        ("io_read_lines", lambda: bench_io_read_lines(io_read_path)),
        ("io_read_whole", lambda: bench_io_read_whole(io_read_path)),
        ("io_write_small", lambda: bench_io_write_small(io_write_path)),
        ("recursion_fib", bench_recursion_fib),
        ("float_loop", bench_float_loop),
        ("bytes_ops", bench_bytes_ops),
        ("bytes_build", bench_bytes_build),
    ]
    out: dict[str, tuple[float, int]] = {}
    for name, fn in cases:
        t0 = time.perf_counter()
        check = fn()
        ms = (time.perf_counter() - t0) * 1000.0
        out[name] = (ms, check)

    proc = subprocess.run(
        [sys.executable, __file__, "--print-many"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        encoding="utf-8",
        check=True,
    )
    _, ms_s, check_s = proc.stderr.strip().split("\t")
    out["print_many"] = (float(ms_s), int(check_s))
    return out


def parse_lines(text: str) -> dict[str, tuple[float, int]]:
    out: dict[str, tuple[float, int]] = {}
    for line in text.strip().splitlines():
        name, ms_s, check_s = line.split("\t")
        out[name] = (float(ms_s), int(check_s))
    return out


def carnelian_cmd() -> list[str]:
    target = os.environ.get("CARGO_TARGET_DIR")
    if target:
        exe = Path(target) / "debug" / ("carnelian.exe" if os.name == "nt" else "carnelian")
        if exe.exists():
            return [str(exe)]
    return [sys.executable, "-m", "carnelian"]


def run_carnelian_round(io_read_path: str, io_write_path: str) -> dict[str, tuple[float, int]]:
    cmd = carnelian_cmd()
    proc = subprocess.run(
        [*cmd, "run", "--release", str(CRN), io_read_path, io_write_path],
        capture_output=True,
        encoding="utf-8",
        check=True,
    )
    out = parse_lines(proc.stdout)

    proc2 = subprocess.run(
        [*cmd, "run", "--release", str(CRN), "print_many"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        encoding="utf-8",
        check=True,
    )
    out.update(parse_lines(proc2.stderr))
    return out


def main() -> None:
    if len(sys.argv) >= 2 and sys.argv[1] == "--print-many":
        t0 = time.perf_counter()
        check = bench_print_many()
        ms = (time.perf_counter() - t0) * 1000.0
        print(f"print_many\t{ms:.3f}\t{check}", file=sys.stderr)
        return

    rounds = int(sys.argv[1]) if len(sys.argv) >= 2 else 3
    with tempfile.TemporaryDirectory(prefix="carn-speed-") as tmp:
        io_read = Path(tmp) / "input.txt"
        io_write = Path(tmp) / "output.txt"
        io_read.write_text("alpha,beta,gamma,1234567890\n" * 40_000, encoding="utf-8", newline="\n")

        # Warm up Carnelian release build once so compile time is out of the loop.
        run_carnelian_round(str(io_read), str(io_write))

        py_runs = [run_python_round(str(io_read), str(io_write)) for _ in range(rounds)]
        cr_runs = [run_carnelian_round(str(io_read), str(io_write)) for _ in range(rounds)]

    names = list(py_runs[0].keys())
    header = (
        f"CPython {platform.python_version()} vs Carnelian --release "
        f"({platform.system()}, median of {rounds})\n"
    )
    print(header)
    print(
        f"{'Benchmark':18s} | {'Python (ms)':>11s} | {'Carnelian (ms)':>14s}"
        f" | {'Speedup':>9s} | Check"
    )
    print("-" * 74)
    for name in names:
        py_ms = statistics.median(r[name][0] for r in py_runs)
        cr_ms = statistics.median(r[name][0] for r in cr_runs)
        py_ck = py_runs[0][name][1]
        cr_ck = cr_runs[0][name][1]
        ratio = py_ms / cr_ms if cr_ms > 0 else float("inf")
        mark = "OK" if py_ck == cr_ck else f"DIFF({py_ck}!={cr_ck})"
        flag = "  <-- SLOW!" if ratio < 2.0 else ""
        print(f"{name:18s} | {py_ms:11.1f} | {cr_ms:14.1f} | {ratio:8.2f}x | {mark}{flag}")


if __name__ == "__main__":
    main()
