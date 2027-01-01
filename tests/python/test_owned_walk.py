"""A last walk over an owned list can hand each item to its next owner."""

from pathlib import Path

from test_crate_checks import check
from test_run import run

JOBS = """class Job:
    number: int


def finish(job: own Job) -> int:
    return job.number


"""


def test_each_job_can_change_owners(tmp_path: Path):
    """A list can give up its jobs or the pointers it holds to them."""
    program = JOBS + """def keep(jobs: own list[own Job]) -> own list[own Job]:
    kept: list[own Job] = []
    for job in jobs:
        if job.number > 0:
            kept.append(job)
    return kept


def total(jobs: own list[own Job]) -> int:
    result = 0
    for job in jobs:
        result += finish(job)
    return result


def handles(jobs: own list[Job]) -> list[Job]:
    result: list[Job] = []
    for job in jobs:
        result.append(job)
    return result


def consume(jobs: own list[Job]) -> int:
    for job in jobs:
        return finish(job)
    return -1


def main():
    print(total(keep([Job(2), Job(-1), Job(5)])))
    print([job.number for job in handles([Job(3), Job(7)])])
    print(consume([Job(9), Job(10)]), consume([]))
"""
    assert run(tmp_path, program) == (0, "7\n[3, 7]\n9 -1\n", "")


def test_independent_errors_do_not_change_the_walk(tmp_path: Path):
    """Choose the consuming walk for each intact body, even in a file with another error."""
    walk = """def keep(jobs: own list[own Job]) -> own list[own Job]:
    kept: list[own Job] = []
    for job in jobs:
        if job.number > 0:
            kept.append(job)
    return kept
"""
    broken = "def broken():\n    missing()\n\n\n"
    for code in (
        broken + walk,
        walk + "\n\n" + broken,
        walk.replace("    kept:", "    missing()\n    kept:"),
    ):
        (tmp_path / "main.crn").write_text(JOBS + code, encoding="utf-8")
        result = check(tmp_path, "main.crn")
        assert result.returncode == 1 and "no function `missing`" in result.stderr
        assert ": type:" not in result.stderr, result.stderr


def test_another_pointer_prevents_taking_a_job(tmp_path: Path):
    """Owning the container does not turn an aliased item into a unique one."""
    program = JOBS + """def consume(jobs: own list[Job]):
    for job in jobs:
        print(finish(job))


def main():
    first = Job(5)
    consume([first, first])
"""
    code, out, err = run(tmp_path, program)
    assert code != 0 and not out and "still has it" in err


def test_a_conditional_handoff_does_not_unwrap_a_shared_list(tmp_path: Path):
    """Even an empty walk must not inspect or take the tuple's other list handle."""
    program = JOBS + """def inspect(jobs: own list[Job]):
    pair = (jobs, 1)
    for job in jobs:
        if job.number < 0:
            print(finish(job))
    print(len(pair[0]))


def main():
    inspect([])
    inspect([Job(3)])
"""
    assert run(tmp_path, program) == (0, "0\n1\n", "")


def test_a_call_can_keep_a_list(tmp_path: Path):
    """An indirect handle prevents taking the source even if no iteration takes an item."""
    program = JOBS + """def save(mutable bag: list[list[Job]], items: list[Job]):
    bag.append(items)


def inspect(jobs: own list[Job]):
    bag: list[list[Job]] = []
    save(bag, jobs)
    for job in jobs:
        if job.number < 0:
            print(finish(job))
    print(len(bag[0]))


def main():
    inspect([])
    inspect([Job(3)])
"""
    assert run(tmp_path, program) == (0, "0\n1\n", "")


def test_a_callback_can_keep_the_list(tmp_path: Path):
    """The callback may keep an argument, no matter where the callback was stored."""
    program = JOBS + """class Hook:
    cb: (list[Job]) -> int


def inspect(jobs: own list[Job], cb: (list[Job]) -> int):
    _ = cb(jobs)
    for job in jobs:
        if job.number < 0:
            print(finish(job))


def main():
    saved: list[list[Job]] = []

    def keep(xs: list[Job]) -> int:
        saved.append(xs)
        return len(xs)

    inspect([], keep)
    inspect([Job(3)], keep)
    print(len(saved[0]), len(saved[1]))
"""
    for call in ("cb(jobs)", "Hook(cb).cb(jobs)", "[cb][0](jobs)"):
        assert run(tmp_path, program.replace("cb(jobs)", call)) == (0, "0 1\n", "")


def test_alias_of_the_item_can_be_given_away(tmp_path: Path):
    """The use that needs the original may be under a second or third name."""
    program = JOBS + """def total(jobs: own list[own Job]) -> int:
    n = 0
    for job in jobs:
        other = job
        again = other
        n += finish(again)
    return n


def main():
    print(total([Job(2), Job(5)]), total([]))
"""
    assert run(tmp_path, program) == (0, "7 0\n", "")


def test_inner_function_reads_the_outer_list(tmp_path: Path):
    """A captured list remains available on each invocation."""
    program = JOBS + """def show(jobs: own list[Job]):
    def total() -> int:
        n = 0
        for job in jobs:
            n += job.number
        return n

    print(total(), total(), len(jobs))


def main():
    show([Job(3), Job(4)])
"""
    assert run(tmp_path, program) == (0, "7 7 2\n", "")


def test_exit_paths(tmp_path: Path):
    """Break, return and errors all leave the remaining jobs with the iterator."""
    program = JOBS + """class Failed(Exception):
    pass


def work(jobs: own list[own Job], mode: int) -> int raise Failed:
    for job in jobs:
        value = finish(job)
        if mode == 0:
            break
        if mode == 1:
            return value
        raise Failed()
    return 0


def main():
    for mode in range(3):
        try:
            print(work([Job(7), Job(8)], mode))
        except Failed:
            print("failed")
"""
    assert run(tmp_path, program) == (0, "0\n7\nfailed\n", "")


def test_a_read_does_not_take_an_escaped_list(tmp_path: Path):
    """An alias hidden in another container does not prevent a read-only loop."""
    program = JOBS + """def show(jobs: own list[Job]):
    pair = (jobs, 1)
    for job in jobs:
        print(job.number)
    print(len(pair[0]))


def total(jobs: own list[own Job | None]) -> int:
    result = 0
    for job in jobs:
        if job is not None:
            result += job.number
    return result


def main():
    show([Job(8), Job(9)])
    print(total([Job(2), None, Job(5)]))
"""
    assert run(tmp_path, program) == (0, "8\n9\n2\n7\n", "")


def test_still_live_lists_are_borrowed(tmp_path: Path):
    """Uses inside the loop, after it and on a back edge retain the live list."""
    program = JOBS + """def changed(jobs: own list[own Job]):
    for job in jobs:
        job.number += 1
    print(jobs[0].number)
    for round_no in range(2):
        for job in jobs:
            print(round_no, job.number)


def together_with_list(jobs: own list[own Job]):
    for job in jobs:
        print(job.number, len(jobs))


def main():
    changed([Job(3)])
    together_with_list([Job(4)])
"""
    assert run(tmp_path, program) == (0, "4\n0 4\n1 4\n4 1\n", "")
