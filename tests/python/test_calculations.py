"""Check ordinary calculations separately, but build one Python extension for all of them."""

import ast
import copy
import importlib.util
import itertools
import math
import sys
from concurrent.futures import Future
from pathlib import Path

import pytest
from calculations import algorithms, measurements, records, sequences

from carnelian._rs import specialization
from carnelian.compiling import CompileWarning, select
from carnelian.compiling.native import boundary, module, submit
from carnelian.compiling.values import Unsupported


class Batch:
    def __init__(self):
        self.imports = set()
        self.declarations = {}
        self.exports = {}

    def submit(self, request):
        # Another example must not supply a missing binding or make this one type-check.
        name = "example_" + request.source.name
        text = module(request, name)
        try:
            specialization(text, None)
        except ImportError as error:
            raise Unsupported(str(error)) from None
        imports, body = text.split(f"export {name} to python\n", 1)
        self.imports.update(imports.splitlines())
        # A constant or helper shared by several examples needs just one declaration.
        for node in ast.parse(body).body:
            self.declarations[ast.get_source_segment(body, node)] = None
        assert name not in self.exports
        self.exports[name] = Future()
        return self.exports[name]

    def build(self):
        exports = f"export {', '.join(self.exports)} to python"
        text = "\n\n".join([*sorted(self.imports), exports, *self.declarations, ""])
        path, name = specialization(text, sys.executable)
        spec = importlib.util.spec_from_file_location(name, path)
        library = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(library)
        for entry, future in self.exports.items():
            future.set_result(boundary(getattr(library.part0, entry)))


@pytest.mark.filterwarnings("ignore::carnelian.compiling.CompileWarning")
def test_calculations():
    batch = Batch()
    groups = [(sequences, 18), (measurements, 20), (algorithms, 17), (records, 19)]
    cases = []
    for group, minimum in groups:
        examples = []
        for fn in vars(group).values():
            if not hasattr(fn, "sample_args"):
                continue
            wrapped = select(fn, batch.submit)
            wrapped(*copy.deepcopy(fn.sample_args))
            examples.append((fn, wrapped))
        assert len(examples) == 20
        cases.append((minimum, examples))

    batch.build()
    for minimum, examples in cases:
        missed = {}
        for original, wrapped in examples:
            args = copy.deepcopy(original.sample_args)
            expected = original(*copy.deepcopy(args))
            actual = wrapped(*args)
            assert type(actual) is type(expected) and repr(actual) == repr(
                expected
            ), original.__name__
            assert args == original.sample_args, original.__name__
            info = wrapped.compile_info()
            if not info["native_calls"]:
                missed[original.__name__] = info["reasons"] or "replayed"
        assert len(examples) - len(missed) >= minimum, missed


def sample(tmp_path, batch, name, args, body):
    path = tmp_path / f"{name}.py"
    text = f"def {name}({args}):\n    {body}\n"
    path.write_text(text, encoding="utf8")
    scope = {"__name__": name, "math": math}
    exec(compile(text, str(path), "exec", dont_inherit=True), scope)
    original = scope[name]
    return original, select(original, batch.submit if batch else submit)


@pytest.mark.filterwarnings("ignore::carnelian.compiling.CompileWarning")
def test_storage_and_conversions(tmp_path):
    batch = Batch()
    ready = []
    rows = [[3], [1]]
    copies = [
        "xs[:]",
        "xs[::-1]",
        "list(xs)",
        "xs.copy()",
        "xs + xs",
        "sorted(xs)",
        "[x for x in xs]",
    ]
    for i, (part, fmt) in enumerate(
        itertools.product(copies, ["[{0}, {0}]", "({0}, {0})", "{{0:{0}, 1:{0}}}"])
    ):
        expr = "return " + fmt.format(part)
        _, shared = sample(tmp_path, batch, f"borrowed_{i}", "xs:list[list[int]]", expr)
        shared(rows)
        original, fresh = sample(tmp_path, batch, f"fresh_{i}", "xs:list[int]", expr)
        fresh([1])
        ready.append((original, fresh, shared))

    sums = []
    for kind in (int, float):
        ty = kind.__name__
        original, compiled = sample(
            tmp_path, batch, f"total_{ty}", f"xs:list[{ty}], start:{ty}", "return sum(xs, start)"
        )
        compiled([kind(2)], kind(1))
        sums.append((kind, original, compiled))
    explicit, converted = sample(
        tmp_path, batch, "converted", "x:int, y:float", "return min(float(x), y), x + y, x < y"
    )
    converted(1, 0.5)
    batch.build()

    for original, fresh, shared in ready:
        xs = [3, 1]
        value = fresh(xs)
        assert repr(value) == repr(original(xs)) and value[0] is not value[1]
        assert value[0] is not xs and value[1] is not xs
        assert fresh.compile_info()["native_calls"] == 1, fresh.compile_info()
        nested = shared(rows)
        assert nested[0][0] is nested[1][0] and any(nested[0][0] is row for row in rows)
        assert shared.compile_info()["native_calls"] == 0

    for kind, original, compiled in sums:
        for values, seed in [
            ([], -0.0),
            ([-0.0], -0.0),
            ([10**20, 1, -(10**20)], 0),
            ([1e-16, 1e-16], 1),
        ]:
            xs = [kind(x) for x in values]
            expected = original(xs, kind(seed))
            got = compiled(xs, kind(seed))
            assert type(got) is kind and repr(got) == repr(expected)
        assert compiled.compile_info()["native_calls"] == 4, compiled.compile_info()
    assert converted(10**20 + 1, 1e20) == explicit(10**20 + 1, 1e20)
    assert converted.compile_info()["native_calls"] == 1


@pytest.mark.parametrize(
    "body, reason",
    [
        ("xs.append(1)\n    return len(xs)", "change an argument"),
        ("return xs", "share mutable storage"),
        ('return f"{len(xs):_}"', "format specifier"),
    ],
)
def test_refusal_reason_and_location(tmp_path, body, reason):
    original, fn = sample(tmp_path, None, "reason", "xs:list[int]", body)
    with pytest.warns(CompileWarning, match=reason) as caught:
        assert fn([1]) == original([1])
    assert caught[0].lineno == 2
    assert not any(word in str(caught[0].message) for word in (".crn", "or raise", "mutable xs"))


@pytest.mark.parametrize(
    "operation",
    [
        "min(a, b)",
        "max(a, b)",
        "min(b, a)",
        "max(b, a)",
        "min(a, b, a)",
        "max(b, a, b)",
        "min([a], default=b)",
        "max([a], default=b)",
        "min(a, b) + 0.0",
        "min(a, b) < 2.0",
    ],
)
def test_mixed_extrema_do_not_round_the_selected_integer(tmp_path, operation):
    original, fn = sample(tmp_path, None, "choose", "a:float,b:int", "return " + operation)
    with pytest.warns(CompileWarning):
        assert fn(1.0, 1) == original(1.0, 1)
    for args in [(2.0, 1), (1.0, 2), (1e20, 10**20 + 1)]:
        got, expected = fn(*args), original(*args)
        assert type(got) is type(expected) and got == expected
    assert fn.compile_info()["native_calls"] == 0


def argument_cases():
    table = Path(__file__).parents[2] / "src/carnelian-rust/check/tests/operations.tsv"
    for row in table.read_text(encoding="utf8").splitlines():
        family, _, *calls = row.split("\t")
        if family != "arguments":
            continue
        for call in calls:
            width = 2 + int(call.endswith("c)") or call.endswith("c))"))
            for types in itertools.product((int, float), repeat=width):
                yield call, types


def arguments(call, types):
    for a, b, c in [(4, 2, 3), (1, 3, 2), (2, 1, 1), (0, 0, 0), (-1, 2, 1), (3, -2, 2)]:
        values = tuple(t(x) for t, x in zip(types, (a, b, c), strict=False))
        if "xs" in call:
            yield [values[0]], values[1]
            yield [], values[1]
        elif call.startswith("d."):
            yield *values, 1
            yield *values, 2
        else:
            yield values


def result(fn, args):
    try:
        value = fn(*args)
    except (ValueError, TypeError, ArithmeticError) as exc:
        return type(exc), exc.args
    return type(value), repr(value)


@pytest.mark.filterwarnings("ignore::carnelian.compiling.CompileWarning")
def test_argument_matrix(tmp_path):
    batch = Batch()
    cases = []
    for i, (call, types) in enumerate(argument_cases()):
        names = ["xs" if "xs" in call else "a", "b", "c"][: len(types)]
        body = "return " + call
        if call.startswith("d."):
            names.append("key")
            body = "d = {1:a}\n    " + body
        original, wrapped = sample(tmp_path, batch, f"operation_{i}", ", ".join(names), body)
        inputs = list(arguments(call, types))
        assert result(wrapped, inputs[0]) == result(original, inputs[0])
        cases.append((call, original, wrapped, inputs))

    batch.build()
    for call, original, wrapped, inputs in cases:
        for args in inputs:
            assert result(wrapped, args) == result(original, args), (call, args)
    assert len(cases) == 136
    assert sum(bool(fn.compile_info()["native_calls"]) for _, _, fn, _ in cases) >= 40


@pytest.mark.parametrize("op", ["sum(xs, s)", "sum(xs, start=s)", "sum(x for x in xs) + sum(xs,s)"])
@pytest.mark.parametrize("items,seed", [("float", "int"), ("int", "float")])
def test_sum_keeps_start_and_item_types(tmp_path, op, items, seed):
    original, fn = sample(tmp_path, None, "total", f"xs:list[{items}],s:{seed}", "return " + op)
    cases = (
        [([1.5, 2.5], 0), ([], 10), ([1e-16, 1e-16], 1)]
        if items == "float"
        else [([1, 2], 0.0), ([10**20, 1, -(10**20)], 0.0), ([10**20, -(10**20)], 1.0)]
    )
    with pytest.warns(CompileWarning):
        for args in cases:
            got, expected = fn(*args), original(*args)
            assert type(got) is type(expected) and got == expected
    assert fn.compile_info()["native_calls"] == 0
