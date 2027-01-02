"""Benchmark suite for Pebble interpreter performance."""

from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
EXE = ROOT / "work" / "pebble.exe"

BENCHMARKS = [
    (
        "fib(30)",
        """
fn fib(n) {
    if n <= 1 { return n }
    return fib(n - 1) + fib(n - 2)
}
print(fib(30))
""",
        "832040\n",
    ),
    (
        "sum_1m",
        """
let i = 0
let s = 0
while i < 1000000 {
    s = s + i
    i = i + 1
}
print(s)
""",
        "499999500000\n",
    ),
    (
        "sieve_100k",
        """
let limit = 100000
let is_prime = []
let i = 0
while i <= limit {
    push(is_prime, true)
    i = i + 1
}
is_prime[0] = false
is_prime[1] = false
let p = 2
while p * p <= limit {
    if is_prime[p] {
        let m = p * p
        while m <= limit {
            is_prime[m] = false
            m = m + p
        }
    }
    p = p + 1
}
let count = 0
let k = 0
while k <= limit {
    if is_prime[k] {
        count = count + 1
    }
    k = k + 1
}
print(count)
""",
        "9592\n",
    ),
    (
        "tak(18,12,6)",
        """
fn tak(x, y, z) {
    if y < x {
        return tak(tak(x - 1, y, z), tak(y - 1, z, x), tak(z - 1, x, y))
    }
    return z
}
print(tak(18, 12, 6))
""",
        "7\n",
    ),
    (
        "closures_200k",
        """
fn make_adder(start) {
    let n = start
    return fn(x) {
        n = n + x
        return n
    }
}
let acc = make_adder(0)
let i = 0
while i < 200000 {
    acc(1)
    i = i + 1
}
print(acc(0))
""",
        "200000\n",
    ),
]


def main():
    with tempfile.TemporaryDirectory() as td:
        for name, code, expected in BENCHMARKS:
            p = Path(td) / f"{name}.pbl"
            p.write_text(code, encoding="utf-8")
            times = []
            for _ in range(3):
                t0 = time.perf_counter()
                res = subprocess.run([str(EXE), str(p)], capture_output=True, text=True, encoding="utf-8")
                dt = (time.perf_counter() - t0) * 1000.0
                assert res.returncode == 0, f"{name} failed: {res.stderr}"
                assert res.stdout == expected, f"{name} wrong output: {res.stdout!r} != {expected!r}"
                times.append(dt)
            times.sort()
            print(f"{name:15s}: median {times[1]:7.1f} ms  (runs: {[round(t, 1) for t in times]})")


if __name__ == "__main__":
    main()
