"""A parent, compilation job or cached library may disappear at any handoff."""

import os
import subprocess
import sys

import pytest

FORK = """import multiprocessing as mp
import os
import sys
import threading
import warnings

import carnelian
from carnelian.compiling import background

mode, stage = sys.argv[1:]
parent = os.getpid()
entered = threading.Event()
release = threading.Event()
prepare, load = background.prepare, background.load


def pause(fn, name):
    def wrapped(*args):
        if __name__ == '__main__' and os.getpid() == parent and stage == name:
            entered.set()
            assert release.wait(180)
        return fn(*args)
    return wrapped


background.prepare = pause(prepare, 'build')
background.load = pause(load, 'load')


@carnelian.compile
def twice(x):
    return x + x


def ready():
    for job in list(background._jobs.values()):
        job.result(timeout=120)


def child():
    assert not background._jobs and not background._queue
    assert twice.compile_info()['signatures'] == {}
    assert twice(3) == 6 and twice(1.25) == 2.5
    ready()
    assert twice(7) == 14 and twice(0.25) == 0.5
    assert twice.compile_info()['native_calls'] == 2


if __name__ == '__main__':
    assert twice(2) == 4
    if stage == 'load':
        ready()
        thread = threading.Thread(target=twice.compile_info)
        thread.start()
    assert entered.wait(10)
    try:
        if mode == 'os':
            pid = os.fork()
            if pid == 0:
                child()
                os._exit(0)
            assert os.waitpid(pid, 0)[1] == 0
        else:
            process = mp.get_context(mode).Process(target=child)
            process.start()
            process.join(150)
            assert process.exitcode == 0
    finally:
        release.set()
    if stage == 'load':
        thread.join(10)
    ready()
    assert twice(6) == 12 and twice.compile_info()['native_calls'] == 1
"""


@pytest.mark.skipif(not hasattr(os, "fork"), reason="requires POSIX fork")
@pytest.mark.parametrize("mode", ["os", "fork", "forkserver"])
@pytest.mark.parametrize("stage", ["build", "load"])
def test_fork_during_background_work(tmp_path, mode, stage):
    script = tmp_path / "at_fork.py"
    script.write_text(FORK, encoding="utf8")
    subprocess.run([sys.executable, "-B", str(script), mode, stage], timeout=240, check=True)


CACHE = """import sys
import warnings
from pathlib import Path
import carnelian
from carnelian.compiling import CompileWarning, background

@carnelian.compile
def square(x):
    return x * x


def wait():
    job, = background._jobs.values()
    return job.result(timeout=120)


assert square(2) == 4
first = wait()
path = Path(first.path)
if sys.argv[1] == 'break':
    path.write_bytes(bytes.fromhex(sys.argv[2]))
    print(path)
else:
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter('always', CompileWarning)
        assert square(3) == 9
        repaired = wait()
        assert repaired.repaired and repaired.path == first.path
        assert path.with_suffix('.bad').read_bytes() == bytes.fromhex(sys.argv[2])
        if sys.argv[1] == 'again':
            path.write_bytes(b'invalid again')
        assert square(4) == 16 and square(5) == 25
        assert repaired is wait()
        if sys.argv[1] == 'again':
            assert len(seen) == 1 and 'rebuilt' in str(seen[0].message)
            assert square.compile_info()['native_calls'] == 0
        else:
            assert not seen and square.compile_info()['native_calls'] >= 2
"""


@pytest.mark.parametrize(
    "content,mode", [("", "recover"), ("61626364", "recover"), ("00", "again")]
)
def test_broken_artifact_rebuilt_once(tmp_path, content, mode):
    script = tmp_path / "cache.py"
    script.write_text(CACHE, encoding="utf8")
    for action in ("break", mode):
        subprocess.run(
            [sys.executable, "-B", str(script), action, content], check=True, timeout=240
        )
