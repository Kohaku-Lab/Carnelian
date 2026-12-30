"""Python goes on while a function of Rust runs, where that is right."""

import os
import subprocess
import sys
import threading
import time
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

WAITING = Path(__file__).resolve().parents[1] / "corpus" / "python" / "waiting"
SECONDS = 0.4
STEPS = os.getenv("CARNELIAN_STEPS") == "1"


@pytest.fixture(scope="module")
def waiting_source(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """Keep object calls attached in the step generator."""
    path = WAITING / "main.crn"
    if not STEPS:
        return path
    source = path.read_text(encoding="utf-8").replace(
        "export told, Timer, by_timer to python",
        "export Timer, by_timer to python\nexport told to python",
    )
    path = tmp_path_factory.mktemp("waiting") / "main.crn"
    path.write_text(source, encoding="utf-8")
    return path


@pytest.fixture(scope="module")
def waiting(waiting_source: Path) -> ModuleType:
    return build_extension("waiting", to_rust(waiting_source))


def goes_on(work: Callable[[], object]) -> bool:
    """Whether this thread does something while another one is in `work`."""
    inside = threading.Event()
    ends: list[float] = []

    def run():
        inside.set()
        work()
        ends.append(time.perf_counter())

    thread = threading.Thread(target=run)
    thread.start()
    inside.wait()

    # A sleep ends in the middle of the work, if nothing holds this thread back.
    time.sleep(SECONDS / 8)
    woken = time.perf_counter()
    thread.join()
    return woken < ends[0] - SECONDS / 8


def test_a_long_function_lets_others_run(waiting: ModuleType):
    assert goes_on(lambda: waiting.by_itself(SECONDS))
    assert goes_on(lambda: waiting.told(SECONDS))


def test_a_program_can_say_that_it_does_not(waiting: ModuleType):
    assert not goes_on(lambda: waiting.alone(SECONDS))


def test_objects_of_python_stay_with_it(waiting: ModuleType):
    clock = waiting.Clock(SECONDS)
    if STEPS and not os.getenv("CARNELIAN_FORM"):
        with ThreadPoolExecutor(max_workers=1) as worker:
            for work in (clock.wait, lambda: waiting.by_clock(clock)):
                with pytest.raises(RuntimeError, match="this Clock belongs to the thread"):
                    worker.submit(work).result()
        return
    assert not goes_on(clock.wait)
    assert not goes_on(lambda: waiting.by_clock(clock))


def test_a_class_can_let_others_run(waiting: ModuleType):
    if STEPS:
        checked = subprocess.run(
            [sys.executable, "-m", "carnelian", "check", WAITING / "main.crn"],
            capture_output=True,
            encoding="utf-8",
            check=False,
        )
        assert checked.returncode != 0
        assert "`Timer` uses a shared object" in checked.stderr
        assert "`by_timer` gets more than plain data as `timer`" in checked.stderr
        return
    timer = waiting.Timer(SECONDS)
    assert goes_on(timer.wait) and timer.count == 1
    assert goes_on(lambda: waiting.by_timer(timer))


def test_an_error_comes_back(waiting: ModuleType):
    with pytest.raises(waiting.Late):
        waiting.failing(0.0)


def test_only_long_ones_are_released(waiting_source: Path):
    made = to_rust(waiting_source)
    text = made if isinstance(made, str) else str(made)
    of = {part.split("(")[0]: part for part in text.split("fn call_")[1:]}

    released = {name for name, part in of.items() if ".detach(" in part.split("#[pyo3")[0]}
    assert "by_itself" in released and "short" not in released
