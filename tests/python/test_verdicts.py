"""Checks every Python 3.13 ASDL shape in `tests/syntax/verdicts.json` against Carnelian."""

from __future__ import annotations

import asyncio
import concurrent.futures
import contextlib
import io
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest
from crates import TARGET, build_group

VERDICTS_FILE = Path(__file__).resolve().parents[1] / "syntax" / "verdicts.json"
ALLOWED_REASONS = frozenset({"G", "N", "T", "M", "E", "C", "D", "R", "U", "L"})
CARNELIAN = Path(sys.executable).with_name("carnelian.exe" if os.name == "nt" else "carnelian")


def _safe_name(case_id: str) -> str:
    return re.sub(r"[^A-Za-z0-9_]", "_", case_id).lower()


def validate_case(case: dict[str, Any]) -> None:
    """Rejects any entry that lacks a verdict, a valid reason code, or an explanation."""
    assert "batch" not in case, f"{case.get('id')}: internal `batch` field does not belong here"
    for key in ("id", "node", "field", "shape", "code", "verdict"):
        val = case.get(key)
        assert isinstance(val, str) and val.strip(), f"case missing `{key}`: {case.get('id')}"

    verdict = case["verdict"]
    assert verdict in ("accept", "reject"), f"{case['id']}: invalid verdict {verdict!r}"

    if verdict == "reject":
        reason = case.get("reason")
        assert reason in ALLOWED_REASONS, (
            f"{case['id']}: rejected case must name a reason in {sorted(ALLOWED_REASONS)}, "
            f"got {reason!r}"
        )
        why = case.get("why")
        assert isinstance(why, str) and why.strip(), f"{case['id']}: rejected case needs `why`"
    else:
        output = case.get("output")
        assert output in ("same", "different"), f"{case['id']}: invalid output {output!r}"
        if output == "different":
            why = case.get("why")
            assert isinstance(why, str) and why.strip(), f"{case['id']}: different case needs `why`"
            assert "python_stdout" in case, f"{case['id']}: different case needs `python_stdout`"
            assert (
                "carnelian_stdout" in case or "carnelian_stops" in case
            ), f"{case['id']}: different case needs `carnelian_stdout` or `carnelian_stops`"


def _load_cases() -> list[dict[str, Any]]:
    data = json.loads(VERDICTS_FILE.read_text(encoding="utf-8"))
    return data["cases"]


def _write_case_dir(root: Path, case: dict[str, Any], code: str | None = None) -> Path:
    folder = root / _safe_name(case["id"])
    folder.mkdir(parents=True, exist_ok=True)
    for rel, text in case.get("extra_files", {}).items():
        target = folder / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8", newline="\n")
    main_crn = folder / "main.crn"
    main_crn.write_text(case["code"] if code is None else code, encoding="utf-8", newline="\n")
    return main_crn


def _cli(args: list[str], cwd: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(CARNELIAN), *args],
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )


def _run_python(case: dict[str, Any]) -> str:
    src = case.get("py_code", case["code"])
    extra = case.get("py_extra_files", {})
    has_main = case.get("has_main", True)
    is_async = case.get("is_async", False)

    if extra:
        py_dir = TARGET / "verdicts-py" / _safe_name(case["id"])
        py_dir.mkdir(parents=True, exist_ok=True)
        for rel, text in extra.items():
            (py_dir / rel).write_text(text, encoding="utf-8", newline="\n")
        full = src + ("\nmain()\n" if has_main else "")
        script = py_dir / "main.py"
        script.write_text(full, encoding="utf-8", newline="\n")
        ran = subprocess.run(
            [sys.executable, str(script)],
            cwd=py_dir,
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=True,
        )
        return ran.stdout.replace("\r\n", "\n")

    ns: dict[str, Any] = {"__name__": "__main__"}
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        exec(compile(src, f"<{case['id']}>", "exec"), ns)
        if has_main:
            result = ns["main"]()
            if is_async or asyncio.iscoroutine(result):
                asyncio.run(result)
    return buf.getvalue().replace("\r\n", "\n")


@pytest.fixture(scope="module")
def verdict_results() -> dict[str, Any]:
    cases = _load_cases()
    src_root = TARGET / "verdicts-src"
    repair_root = TARGET / "verdicts-repairs"

    def process_one(case: dict[str, Any]) -> tuple[str, dict[str, Any]]:
        main_crn = _write_case_dir(src_root, case)
        if case["verdict"] == "accept":
            extra = case.get("extra_files", {})
            built = _cli(["build", str(main_crn)], main_crn.parent)
            if built.returncode != 0:
                return case["id"], {"ok": False, "stderr": built.stderr}
            extra_rust = {}
            for rel in extra:
                eb = _cli(["build", str(main_crn.parent / rel)], main_crn.parent)
                if eb.returncode != 0:
                    return case["id"], {"ok": False, "stderr": eb.stderr}
                extra_rust[Path(rel).stem] = eb.stdout
            return case["id"], {"ok": True, "rust": built.stdout, "extra_rust": extra_rust}

        checked = _cli(["check", str(main_crn)], main_crn.parent)
        repair_err = None
        if "repair_code" in case:
            rep = _write_case_dir(repair_root, case, case["repair_code"])
            rep_chk = _cli(["check", str(rep)], rep.parent)
            if rep_chk.returncode != 0:
                repair_err = rep_chk.stderr or rep_chk.stdout
        return case["id"], {
            "accepted": checked.returncode == 0,
            "stderr": (checked.stderr or checked.stdout).replace("\r\n", "\n"),
            "repair_err": repair_err,
        }

    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        checked_map = dict(pool.map(process_one, cases))

    programs: dict[str, str] = {}
    for case in cases:
        if case["verdict"] != "accept":
            continue
        info = checked_map[case["id"]]
        if not info["ok"]:
            continue
        extras = "".join(
            f"pub mod {mod} {{\n{code}}}\n" for mod, code in info["extra_rust"].items()
        )
        rust = info["rust"]
        programs[_safe_name(case["id"])] = (
            f"{extras}pub mod made {{\n{rust}}}\nfn main() {{ made::main() }}\n"
        )

    binary = build_group("verdicts", programs) if programs else None
    return {"checked": checked_map, "binary": binary}


def test_verdicts_schema():
    """Every row in `verdicts.json` is valid, unique, and has a reason when rejected."""
    cases = _load_cases()
    assert len(cases) >= 319
    ids = [c["id"] for c in cases]
    assert len(ids) == len(set(ids)), "duplicate case id in verdicts.json"
    for case in cases:
        validate_case(case)


def test_missing_reason_is_rejected():
    """Adding a rejected syntax shape without a valid reason code fails validation."""
    base = {
        "id": "Sample.bad",
        "node": "Pass",
        "field": "()",
        "shape": "sample",
        "code": "def main():\n    pass\n",
        "verdict": "reject",
    }
    with pytest.raises(AssertionError):
        validate_case(base)
    with pytest.raises(AssertionError):
        validate_case(base | {"reason": "BOGUS", "why": "not a rule code"})
    with pytest.raises(AssertionError):
        validate_case(base | {"reason": "G", "why": "   "})


def test_all_verdicts_and_outputs(verdict_results: dict[str, Any]):
    """Compiler check results, diagnostic expectations, repairs, and runtime outputs all match."""
    cases = _load_cases()
    checked_map = verdict_results["checked"]
    binary: Path | None = verdict_results["binary"]
    failures: list[str] = []

    for case in cases:
        cid = case["id"]
        info = checked_map[cid]
        if case["verdict"] == "reject":
            if info["accepted"]:
                failures.append(f"{cid}: expected reject ({case['reason']}), but check accepted")
                continue
            for expected in case.get("expect_message", []):
                if expected not in info["stderr"]:
                    failures.append(
                        f"{cid}: diagnostic missing {expected!r}; got:\n{info['stderr'].strip()}"
                    )
            if info["repair_err"] is not None:
                failures.append(f"{cid}: repair_code failed check:\n{info['repair_err'].strip()}")
            continue

        if not info["ok"]:
            failures.append(f"{cid}: expected accept, but build failed:\n{info['stderr'].strip()}")
            continue

        assert binary is not None
        ran = subprocess.run(
            [str(binary), _safe_name(cid)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
        )
        min_py = tuple(case.get("min_python", [3, 11]))
        if sys.version_info < min_py and "expected_stdout" in case:
            py_out = case["expected_stdout"]
        else:
            py_out = _run_python(case)
        crn_out = ran.stdout.replace("\r\n", "\n")

        if case["output"] == "same":
            if not py_out:
                failures.append(f"{cid}: accepted case produced no output")
            elif ran.returncode != 0:
                failures.append(
                    f"{cid}: binary stopped (rc={ran.returncode}): {ran.stderr.strip()}"
                )
            elif crn_out != py_out:
                failures.append(f"{cid}: stdout differs: py={py_out!r} crn={crn_out!r}")
        else:
            if py_out != case["python_stdout"]:
                failures.append(f"{cid}: python_stdout changed: got {py_out!r}")
            if "carnelian_stops" in case:
                if ran.returncode == 0 or case["carnelian_stops"] not in ran.stderr:
                    failures.append(
                        f"{cid}: expected stop {case['carnelian_stops']!r}, "
                        f"got rc={ran.returncode} stderr={ran.stderr.strip()!r}"
                    )
            elif ran.returncode != 0 or crn_out != case["carnelian_stdout"]:
                failures.append(
                    f"{cid}: expected crn stdout {case['carnelian_stdout']!r}, "
                    f"got rc={ran.returncode} stdout={crn_out!r} stderr={ran.stderr.strip()!r}"
                )

    assert not failures, "\n\n".join(failures)
