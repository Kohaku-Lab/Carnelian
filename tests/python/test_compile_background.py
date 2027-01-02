"""The public decorator runs Python until the caller can safely load a complete artifact."""

import gc
import inspect
import subprocess
import sys
import threading
import weakref
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

from carnelian.compiling import CompileWarning, background

SOURCE = """import carnelian

FACTOR = 2

@carnelian.compile
def total(x):
    return add(x) * FACTOR

def add(x):
    return x + x
"""


def module(tmp_path, text=SOURCE):
    file = tmp_path / "sample.py"
    file.write_text(text, encoding="utf8")
    scope = {"__name__": "sample"}
    exec(compile(text, str(file), "exec", dont_inherit=True), scope)
    return scope


@pytest.fixture
def jobs(monkeypatch):
    pending = {}
    monkeypatch.setattr(background, "_jobs", pending)
    return pending


def ready(jobs):
    assert jobs
    return [future.result(timeout=180) for future in jobs.values()]


def test_same_key_separate_wrappers_and_threads(tmp_path, jobs, monkeypatch):
    entered = threading.Event()
    release = threading.Event()
    main = threading.get_ident()
    builds = []
    loads = []
    prepare, load = background.prepare, background.load

    def delay(request, entry, rejected=None):
        builds.append(threading.get_ident())
        entered.set()
        assert release.wait(timeout=30)
        return prepare(request, entry, rejected)

    def receive(artifact):
        loads.append(threading.get_ident())
        return load(artifact)

    monkeypatch.setattr(background, "prepare", delay)
    monkeypatch.setattr(background, "load", receive)
    first, second = module(tmp_path)["total"], module(tmp_path)["total"]
    assert first.__name__ == "total" and str(inspect.signature(first)) == "(x)"
    try:
        assert first(4) == 16 and entered.wait(timeout=5)
        assert second(6) == 24
        with ThreadPoolExecutor(max_workers=8) as pool:
            assert list(pool.map(first, range(32))) == [4 * i for i in range(32)]
        assert len(jobs) == 1 and len(builds) == 1 and builds[0] != main and not loads
        assert first.compile_info()["python_calls"] == 33
    finally:
        release.set()
    ready(jobs)
    assert not loads
    assert first(x=3) == 12 and second(2**200) == 2**202
    assert loads == [main, main]
    assert first.compile_info()["native_calls"] == second.compile_info()["native_calls"] == 1
    assert first(1.25) == 5.0 and len(jobs) == 2
    ready(jobs)
    assert first(2.5) == 10.0 and first.compile_info()["native_calls"] == 2
    assert len(first.compile_info()["signatures"]) == 2


def test_recheck_dependencies_and_defaults_before_loading(tmp_path, jobs, monkeypatch):
    loaded = []
    load = background.load

    def receive(artifact):
        loaded.append(artifact)
        return load(artifact)

    monkeypatch.setattr(background, "load", receive)
    scope = module(tmp_path, SOURCE.replace("total(x)", "total(x=3)"))
    total = scope["total"]
    assert total() == 12
    ready(jobs)
    previous = scope["add"]
    scope["add"] = lambda x: 41
    with pytest.warns(CompileWarning, match="restore") as caught:
        assert total() == 82 and total(5) == 82
    assert len(caught) == 1 and not loaded
    scope["add"] = previous
    assert total() == 12 and len(loaded) == 1
    scope["FACTOR"] = 5
    assert total(2) == 20
    scope["FACTOR"] = 2
    total.__wrapped__.__defaults__ = (7,)
    assert total() == 28 and total.compile_info()["native_calls"] == 1


def test_failed_build_warns_once_and_does_not_hold_callers(tmp_path, jobs, monkeypatch):
    attempts = []

    def fail(request, entry, rejected=None):
        attempts.append(entry)
        raise RuntimeError("build failed")

    monkeypatch.setattr(background, "prepare", fail)
    fn = module(tmp_path)["total"]
    ref = weakref.ref(fn)
    assert fn(1) == 4
    ready(jobs)
    with pytest.warns(CompileWarning, match="compiler") as caught:
        assert [fn(x) for x in range(10)] == [4 * x for x in range(10)]
    assert len(caught) == len(attempts) == 1
    assert fn.compile_info()["native_calls"] == 0
    del fn
    gc.collect()
    assert ref() is None


def test_loaded_target_replays_missing_key_then_stays_ready(tmp_path, jobs):
    source = """import carnelian
@carnelian.compile
def read(values:dict[str,int],key:str):
    return values[key]
"""
    fn = module(tmp_path, source)["read"]
    assert fn({"a": 1}, "a") == 1
    ready(jobs)
    key = "".join(["missing", " key"])
    with pytest.raises(KeyError) as exc:
        fn({}, key)
    assert exc.value.args[0] is key and exc.value.__context__ is None
    info = fn.compile_info()
    assert (info["native_calls"], info["python_calls"], info["replays"]) == (0, 2, 1)
    assert fn({"a": 3}, "a") == fn.__wrapped__({"a": 3}, "a") == 3
    assert fn.compile_info()["native_calls"] == 1


def test_no_cargo(tmp_path, monkeypatch, jobs):
    monkeypatch.setenv("PATH", "")
    fn = module(tmp_path)["total"]
    with pytest.warns(CompileWarning, match="cargo.*rustup.rs.*PATH") as notices:
        assert [fn(i) for i in range(3)] == [0, 4, 8]
    assert len(notices) == 1 and not jobs
    assert fn.compile_info()["python_calls"] == 3


def test_exit_with_incomplete_work(tmp_path):
    script = tmp_path / "short.py"
    script.write_text(
        SOURCE + """
import threading
from carnelian.compiling import background
started = threading.Event()
def blocked(request, entry, rejected=None):
    started.set()
    threading.Event().wait(60)
background.prepare = blocked
assert total(10)==40 and started.wait(5)
""",
        encoding="utf8",
    )
    run = subprocess.run(
        [sys.executable, "-B", str(script)], capture_output=True, timeout=20, check=True
    )
    assert not run.stderr and not run.stdout


def test_version_and_abi_are_part_of_the_key(tmp_path, monkeypatch, jobs):
    requests = []

    def observe(request, stamp, rejected=None):
        requests.append(request)
        return background.Reason(0, "test")

    monkeypatch.setattr(background, "build", observe)
    module(tmp_path)["total"](3)
    ready(jobs)
    (request,) = requests
    normal = background.key(request)
    with monkeypatch.context() as patch:
        patch.setattr(background, "VERSION", "next-release")
        assert background.key(request) != normal
    monkeypatch.setattr(background.sysconfig, "get_config_var", lambda key: "other-abi")
    assert background.key(request) != normal


def test_two_processes_and_restart(tmp_path):
    program = tmp_path / "sample.py"
    run = """
from carnelian.compiling import background
import inspect
import pickle
import os
import stat
import subprocess
import sys
assert total.__name__ == 'total' and total.__doc__ == total.__wrapped__.__doc__
assert inspect.signature(total) == inspect.signature(total.__wrapped__)
assert pickle.loads(pickle.dumps(total)) is total
original = subprocess.run
def observed(*args, **kwargs):
    assert 'cached' not in sys.argv
    for stream in ('stdin', 'stdout', 'stderr'):
        assert stat.S_ISREG(os.fstat(kwargs[stream].fileno()).st_mode)
    result = original(*args, **kwargs)
    log = kwargs['stderr']
    log.seek(0)
    sys.stderr.buffer.write(log.read())
    return result
subprocess.run = observed
assert total(2) == 4 * FACTOR
artifact, = [job.result(timeout=180) for job in background._jobs.values()]
assert total(3) == 6 * FACTOR and total.compile_info()['native_calls'] == 1
print(artifact.path)
"""
    program.write_text(SOURCE + run, encoding="utf8")
    command = [sys.executable, "-B", str(program)]
    with ThreadPoolExecutor(max_workers=2) as pool:
        futures = [
            pool.submit(subprocess.run, command, text=True, capture_output=True, timeout=240)
            for _ in range(2)
        ]
        runs = [f.result() for f in futures]
    assert all(r.returncode == 0 for r in runs), [r.stderr for r in runs]
    assert runs[0].stdout == runs[1].stdout
    artifact = Path(runs[0].stdout.strip())
    assert artifact.is_file() and not artifact.with_suffix(".pdb").exists()
    assert sum(r.stderr.count("compiling specialization.crn") for r in runs) == 1
    modified = artifact.stat().st_mtime_ns
    again = subprocess.run(
        [*command, "cached"], text=True, capture_output=True, timeout=240, check=True
    )
    assert again.stdout == runs[0].stdout and artifact.stat().st_mtime_ns == modified
    assert "compiling specialization.crn" not in again.stderr
    program.write_text(SOURCE.replace("FACTOR = 2", "FACTOR = 3") + run, encoding="utf8")
    changed = subprocess.run(command, text=True, capture_output=True, timeout=240, check=True)
    assert changed.stdout != again.stdout and Path(changed.stdout.strip()).is_file()
