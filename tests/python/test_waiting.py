"""Python goes on while a function of Rust runs, where that is right."""

import threading
import time
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

WAITING = Path(__file__).resolve().parents[1] / "corpus" / "python" / "waiting"
SECONDS = 0.4


@pytest.fixture(scope="module")
def waiting() -> ModuleType:
    return build_extension("waiting", to_rust(WAITING / "main.crn"))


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
    assert not goes_on(clock.wait)
    assert not goes_on(lambda: waiting.by_clock(clock))


def test_a_class_can_let_others_run(waiting: ModuleType):
    timer = waiting.Timer(SECONDS)
    assert goes_on(timer.wait) and timer.count == 1
    assert goes_on(lambda: waiting.by_timer(timer))


def test_an_error_comes_back(waiting: ModuleType):
    with pytest.raises(waiting.Late):
        waiting.failing(0.0)


def test_only_long_ones_are_released():
    made = to_rust(WAITING / "main.crn")
    text = made if isinstance(made, str) else str(made)
    of = {part.split("(")[0]: part for part in text.split("fn call_")[1:]}

    released = {name for name, part in of.items() if ".detach(" in part.split("#[pyo3")[0]}
    assert "by_itself" in released and "short" not in released
