"""Entry selection is testable without compiling, or ever running a call twice."""

import inspect
import warnings
from concurrent.futures import Future
from pathlib import Path

import pytest

from carnelian.compiling import CompileWarning, Unsupported, select


class Builder:
    """Control publication independently of the calling thread."""

    def __init__(self):
        self.requests = []
        self.pending = []

    def __call__(self, request):
        self.requests.append(request)
        self.pending.append(Future())
        return self.pending[-1]


def module(tmp_path: Path, text: str):
    """Execute a fixture as a normal file with an instrumented internal decorator."""
    path = tmp_path / "sample.py"
    path.write_text(text, encoding="utf8")
    builder = Builder()
    scope = {"__name__": "sample", "choose": lambda f: select(f, builder)}
    exec(compile(text, str(path), "exec", dont_inherit=True), scope)
    return scope, builder


def test_one_route_per_call_and_real_python_binding(tmp_path):
    scope, builder = module(
        tmp_path,
        '''@choose
def plus(a: int, /, b=2, *, c=4):
    """Add the arguments."""
    return a+b+c
''',
    )
    f = scope["plus"]
    assert inspect.signature(f) == inspect.signature(f.__wrapped__)
    assert f.__name__ == "plus" and f.__doc__ == "Add the arguments."
    assert f(1, c=5) == 8 and f(1, b=4) == 9
    assert len(builder.requests) == 1
    assert tuple(map(str, builder.requests[0].arguments)) == ("int", "int", "int")
    builder.pending[0].set_result(lambda a, b, c: (a, b, c))
    assert f(1, c=7, b=3) == (1, 3, 7)
    assert f(2**100) == (2**100, 2, 4)
    with pytest.raises(TypeError) as original:
        f.__wrapped__(a=1)
    with pytest.raises(TypeError) as wrapper:
        f(a=1)
    assert original.value.args == wrapper.value.args
    info = f.compile_info()
    assert (info["python_calls"], info["native_calls"]) == (3, 2)
    info["signatures"].clear()
    assert len(f.compile_info()["signatures"]) == 1


def test_globals_code_defaults_and_builtins_are_live(tmp_path):
    scope, builder = module(
        tmp_path,
        """LIMIT = 1234567

def helper(x, amount=1):
    return abs(x) + amount

@choose
def total(x: int) -> int:
    return helper(x) + LIMIT
""",
    )
    f = scope["total"]
    assert f(-1) == 1234569
    source = builder.requests[0].source
    assert source.functions == ("total", "helper") and source.constants == ("LIMIT",)
    helper, limit = scope["helper"], scope["LIMIT"]
    builder.pending[0].set_result(lambda x: "native")
    assert f(2) == "native"
    with pytest.warns(CompileWarning, match="restore") as caught:
        scope["LIMIT"] = int(str(limit))
        assert scope["LIMIT"] is not limit and f(3) == limit + 4
        scope["LIMIT"] = limit
        scope["helper"] = lambda x: 10
        assert f(3) == limit + 10
        scope["helper"] = helper
        old = helper.__defaults__
        helper.__defaults__ = (7,)
        assert f(3) == limit + 10
        helper.__defaults__ = old
        code = helper.__code__
        helper.__code__ = (lambda x, amount: 0).__code__
        assert f(3) == limit
        helper.__code__ = code
        scope["abs"] = lambda x: 5
        assert f(3) == limit + 6
        del scope["abs"]
    assert len(caught) == 1 and f(3) == "native"


def test_observation_and_native_errors_are_never_replayed(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def first(items: list[int]) -> int:
    return items[0]
""",
    )
    f = scope["first"]
    with pytest.raises(IndexError):
        f([])
    assert not builder.requests and f([123]) == 123
    calls = []

    def target(items):
        calls.append(1)
        raise KeyError("missing")

    builder.pending[0].set_result(target)
    with pytest.raises(KeyError, match="missing"):
        f([123])
    assert calls == [1]
    info = f.compile_info()
    assert (info["native_calls"], info["python_calls"]) == (1, 2)


def test_types_are_exact_and_checked_again_after_publication(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def number(value):
    return 1
""",
    )
    f = scope["number"]
    for item in (True, 1, 1.0, "a", None, [1], (1, True), {"key": [2]}):
        assert f(item) == 1
        builder.pending[-1].set_result(lambda x: 2)
        assert f(item) == 2
    assert len(builder.requests) == 8
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        for _ in range(3):
            assert f([1, True]) == 1
            assert f([]) == 1
            assert f({"key": [1, 2, 3, False]}) == 1
    assert len(caught) == 2
    assert len(builder.requests) == 8


def test_no_protocol_calls_during_a_probe(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def answer(value):
    return 1
""",
    )

    class NoProbe(type):
        def __hash__(self):
            raise AssertionError("hash")

        def __eq__(self, other):
            raise AssertionError("eq")

    class Custom(list, metaclass=NoProbe):
        def __iter__(self):
            raise AssertionError("iter")

        def __getattribute__(self, name):
            raise AssertionError("attribute")

    iterator = iter([42])
    cycle = []
    cycle.append(cycle)
    shared = [1]
    with pytest.warns(CompileWarning) as caught:
        for value in (iterator, Custom(), [Custom()], cycle, [shared, shared]):
            assert scope["answer"](value) == 1
    assert next(iterator) == 42 and len(caught) == 2
    assert not builder.requests


def test_build_refusal_warns_once_with_location_and_keeps_python(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def calculate(x):
    return x * 2
""",
    )
    f = scope["calculate"]
    assert f(3) == 6
    with pytest.warns(CompileWarning) as caught:
        builder.pending[0].set_exception(Unsupported("use a simpler expression", 3))
        assert f(4) == 8 and f(5) == 10
    assert len(caught) == len(builder.requests) == 1
    assert caught[0].lineno == 3 and Path(caught[0].filename).name == "sample.py"
    assert "use a simpler expression" in str(caught[0].message)
    info = next(iter(f.compile_info()["signatures"].values()))
    assert info["state"] == "python" and info["line"] == 3 and info["python_calls"] == 3


def test_reject_dynamic_source_and_unevaluated_annotation(tmp_path):
    with pytest.warns(CompileWarning, match="annotation"):
        scope, builder = module(
            tmp_path,
            """from __future__ import annotations
@choose
def calculate(x: must_not_run()):
    return x
""",
        )
    assert scope["calculate"](3) == 3 and not builder.requests
    old = scope["calculate"].__wrapped__
    (tmp_path / "sample.py").write_text("def calculate(x):\n    return 42\n", encoding="utf8")
    with pytest.warns(CompileWarning):
        f = select(old, builder)
    assert f(8) == 8 and not builder.requests


def test_forward_helpers_are_checked_before_a_pending_build_can_run(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def calculate(x):
    return later(x)

def later(x):
    return x + EXTRA

EXTRA = 2
""",
    )
    f = scope["calculate"]
    assert f(5) == 7
    assert builder.requests[0].source.functions == ("calculate", "later")
    scope["later"] = lambda x: x - 1
    builder.pending[0].set_result(lambda x: "stale")
    with pytest.warns(CompileWarning, match="restore"):
        assert f(5) == 4
    assert f.compile_info()["native_calls"] == 0


def test_recursion_requests_only_one_build(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def recursive(n: int) -> int:
    return n * recursive(n - 1) if n else 1
""",
    )
    f = scope["recursive"]
    assert f(6) == 720
    assert len(builder.requests) == 1 and f.compile_info()["python_calls"] == 7
    builder.pending[0].set_result(lambda x: "native")
    assert f(1) == "native"
    scope["recursive"] = lambda x: 9
    with pytest.warns(CompileWarning, match="restore"):
        assert f(2) == 18


def test_shared_defaults_are_left_alone(tmp_path):
    with pytest.warns(CompileWarning, match="defaults"):
        scope, builder = module(
            tmp_path,
            """@choose
def save(x, out=[]):
    out.append(x)
    return out
""",
        )
    first = scope["save"](1)
    assert first == [1]
    assert scope["save"](2) is first and first == [1, 2]
    assert not builder.requests


@pytest.mark.parametrize("where", ["entry", "helper", "nested"])
@pytest.mark.parametrize("action", ["X = n", "del X", "abs = n"])
def test_global_writes_never_submit(tmp_path, where, action):
    name = action.split()[0] if "=" in action else "X"
    inner = f"def write(n):\n    global {name}\n    {action}\n    return n\n"
    if where == "entry":
        body = "@choose\n" + inner.replace("write(n)", "run(n)")
    elif where == "helper":
        body = inner + "@choose\ndef run(n):\n    return write(n)\n"
    else:
        nested = "\n".join("    " + line for line in inner.splitlines())
        body = f"@choose\ndef run(n):\n{nested}\n    return write(n)\n"
    text = "X = 1\n" + body
    with pytest.warns(CompileWarning, match="global binding") as caught:
        scope, builder = module(tmp_path, text)
        for value in (1, 42):
            scope["X"] = 1
            assert scope["run"](value) == value
            if action == "del X":
                assert "X" not in scope
            else:
                assert scope[name] == value
    assert len(caught) == 1 and not builder.requests
    assert text.splitlines()[caught[0].lineno - 1].strip() == action


@pytest.mark.parametrize("manual", [False, True])
def test_recursion_with_late_bindings(tmp_path, manual):
    code = """def rec(n):
    return BASE if not n else n + rec(n - 1)

BASE = 10
"""
    scope, builder = module(tmp_path, code if manual else "@choose\n" + code)
    if manual:
        scope["rec"] = select(scope["rec"], builder)
    rec = scope["rec"]
    assert rec(3) == 16 and len(builder.requests) == 1
    builder.pending[0].set_result(lambda n: "ready")
    assert rec(3) == "ready" and not rec.compile_info()["reasons"]
    scope["rec"] = rec.__wrapped__
    with pytest.warns(CompileWarning, match="restore"):
        assert rec(3) == 16


def test_mutual_recursion_with_later_helper(tmp_path):
    scope, builder = module(
        tmp_path,
        """@choose
def even(n):
    return not n or odd(n - 1)

def odd(n):
    return n != 0 and even(n - 1)
""",
    )
    even = scope["even"]
    assert even(4) and not even(3) and len(builder.requests) == 1
    assert builder.requests[0].source.functions == ("even", "odd")
    builder.pending[0].set_result(lambda n: "ready")
    assert even(4) == "ready" and not even.compile_info()["reasons"]


@pytest.mark.parametrize("hint", ["not valid python !!!", "list[Unknown]"])
def test_bad_quoted_hint_points_at_the_annotation(tmp_path, hint):
    with pytest.warns(CompileWarning, match="builtin type annotation") as caught:
        scope, builder = module(tmp_path, f'@choose\ndef f(\n    x: "{hint}"\n):\n    return x\n')
    assert caught[0].lineno == 3 and scope["f"](8) == 8 and not builder.requests
