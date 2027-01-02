"""Hidden acceptance checker for the tiny-language (Pebble) task.

Usage:
    python hidden/check.py FOLDER [--run "cmd ..."] [--perf-timeout SECONDS]
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

HIDDEN_DIR = Path(__file__).resolve().parent
CASES_DIR = HIDDEN_DIR / "cases"
MANIFEST_PATH = CASES_DIR / "manifest.json"


def split_run_cmd(cmd: str) -> list[str]:
    if os.name == "nt":
        parts = shlex.split(cmd, posix=False)
        return [p[1:-1] if len(p) >= 2 and p[0] == p[-1] and p[0] in ('"', "'") else p for p in parts]
    return shlex.split(cmd)


def resolve_base_cmd(folder: Path, run_cmd: str | None) -> list[str]:
    if not run_cmd:
        return [sys.executable, str((folder / "pebble.py").resolve())]
    parts = split_run_cmd(run_cmd)
    if parts:
        candidate = folder / parts[0]
        if not Path(parts[0]).is_absolute() and candidate.exists():
            parts[0] = str(candidate.resolve())
    return parts


def diff_lines(actual: str, expected: str) -> str:
    a_lines = actual.split("\n")
    e_lines = expected.split("\n")
    for idx in range(max(len(a_lines), len(e_lines))):
        al = a_lines[idx] if idx < len(a_lines) else "<EOF>"
        el = e_lines[idx] if idx < len(e_lines) else "<EOF>"
        if al != el:
            return f"line {idx + 1} differs: expected {el!r}, got {al!r}"
    return f"expected {expected!r}, got {actual!r}"


def run_case(base_cmd: list[str], case: dict, perf_timeout: float | None) -> tuple[bool, str]:
    src_path = CASES_DIR / case["file"]
    timeout = float(case.get("timeout", 10.0))
    if case.get("is_perf") and perf_timeout is not None:
        timeout = perf_timeout

    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            [*base_cmd, str(src_path)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
        )
    except subprocess.TimeoutExpired:
        return False, f"timed out after {timeout:.2f}s"
    elapsed = time.perf_counter() - t0

    stdout = proc.stdout.replace("\r\n", "\n")
    stderr = proc.stderr.replace("\r\n", "\n")

    if case["kind"] == "ok":
        if proc.returncode != 0:
            return False, f"expected exit 0, got {proc.returncode}; stderr={stderr.strip()!r}"
        expected = case["expected_stdout"]
        if stdout != expected:
            return False, diff_lines(stdout, expected)
        if case.get("is_perf"):
            return True, f"elapsed={elapsed:.3f}s (limit={timeout:.1f}s)"
        return True, ""

    # Error case
    if proc.returncode == 0:
        return False, f"expected non-zero exit code for error on line {case['error_line']}, got 0 (stdout={stdout[:100]!r})"
    expected_line = int(case["error_line"])
    pat = re.compile(rf"\bline\s+{expected_line}\b", re.IGNORECASE)
    if not pat.search(stderr):
        return False, f"stderr missing 'line {expected_line}': got {stderr.strip()!r}"
    if "expected_stdout_prefix" in case:
        pref = case["expected_stdout_prefix"]
        if not stdout.startswith(pref):
            return False, f"expected stdout before error to start with {pref!r}, got {stdout!r}"
    return True, ""


def main() -> int:
    parser = argparse.ArgumentParser(description="Hidden acceptance suite for tiny-language (Pebble).")
    parser.add_argument("folder", help="Path to submission directory.")
    parser.add_argument(
        "--run",
        dest="run_cmd",
        default=None,
        help='Command to execute the interpreter (default: "python <FOLDER>/pebble.py").',
    )
    parser.add_argument(
        "--perf-timeout",
        type=float,
        default=None,
        help="Override timeout in seconds for performance test cases.",
    )
    args = parser.parse_args()

    folder = Path(args.folder).resolve()
    if not folder.is_dir():
        print(f"FAIL [folder_exists]: directory not found: {folder}")
        print("SUMMARY: 0/1 passed")
        return 1

    base_cmd = resolve_base_cmd(folder, args.run_cmd)
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))

    passed = 0
    for case in manifest["cases"]:
        ok, detail = run_case(base_cmd, case, args.perf_timeout)
        status = "PASS" if ok else "FAIL"
        if ok:
            passed += 1
        print(f"{status} [{case['name']}]" + (f" ({detail})" if detail else ""))

    total = len(manifest["cases"])
    print(f"SUMMARY: {passed}/{total} passed")
    return 0 if passed == total else 1


if __name__ == "__main__":
    raise SystemExit(main())
