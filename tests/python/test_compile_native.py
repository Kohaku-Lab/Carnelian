"""The synchronous compiler must prove a route before it is allowed to execute it."""

import struct
import sys
import traceback

import pytest

from carnelian import _rs
from carnelian.compiling import CompileWarning, select
from carnelian.compiling.native import submit


def module(tmp_path, text, builder=submit):
    path = tmp_path / "original.py"
    path.write_text(text, encoding="utf8")
    scope = {"__name__": "sample", "choose": lambda f: select(f, builder)}
    exec(compile(text, str(path), "exec", dont_inherit=True), scope)
    return scope


def counts(fn):
    info = fn.compile_info()
    return info["python_calls"], info["native_calls"]


def error(fn, *args):
    with pytest.raises(Exception) as caught:
        fn(*args)
    exc = caught.value
    top = traceback.extract_tb(exc.__traceback__)[-1]
    return type(exc), exc.args, str(exc), top.filename, top.name, top.lineno


def test_closed_module_and_scalar_guards(tmp_path, monkeypatch):
    (tmp_path / "Cargo.toml").write_text("invalid = [", encoding="utf8")
    (tmp_path / "specialization.crn").write_text("broken syntax", encoding="utf8")
    monkeypatch.chdir(tmp_path)
    code = """LIMIT = 2

def add(n):
    return n + LIMIT

@choose
def total(x: int=1) -> int:
    return add(x)
"""
    scope = module(tmp_path, code)
    f = scope["total"]
    assert f() == 3 and f(2**200) == 2**200 + 2 and f(x=8) == 10
    other = module(tmp_path, code.replace("LIMIT = 2", "LIMIT = 4"))["total"]
    assert other() == 5 and other(2) == 6 and f(2) == 4
    assert counts(f) == (1, 3) and counts(other) == (1, 1)
    with pytest.warns(CompileWarning, match="restore") as notices:
        scope["LIMIT"] = 5
        assert f(1) == 6
        scope["add"] = lambda n: n - 1
        assert f(1) == 0
    assert len(notices) == 1 and counts(f) == (3, 3)


def test_negative_zero_constant_as_power_base(tmp_path):
    f = module(
        tmp_path,
        """NEG_ZERO = -0.0

@choose
def powers():
    return NEG_ZERO**0.5, NEG_ZERO**0.25, NEG_ZERO**1.0, NEG_ZERO**1.5, NEG_ZERO**2.0
""",
    )["powers"]
    expected = f()
    actual = f()
    assert counts(f) == (1, 1)
    assert all(type(value) is float for value in actual)
    assert struct.pack("!5d", *actual) == struct.pack("!5d", *expected)


@pytest.mark.parametrize("value", ["-2", "-2.5", "-0.0"])
@pytest.mark.parametrize("source", ["N", "PAIR[1][0]", "helper()"])
@pytest.mark.parametrize(
    "expr", ["x ** 2", "x ** 2.0", "2.0 ** x", "-x", "x.as_integer_ratio()", "x[0]"]
)
def test_signed_operand_positions(tmp_path, recwarn, value, source, expr):
    expression = expr.replace("x", source)
    # Warm the route before asking Python to index a number.
    index = expr == "x[0]"
    if index:
        expression += " if ready else 0"
    f = module(
        tmp_path,
        f"""N = {value}
PAIR = (1, ({value},))

def helper(n={value}):
    return n

@choose
def operand(ready:bool):
    return {expression}
""",
    )["operand"]
    f(not index)
    if index:
        assert error(f, True) == error(f.__wrapped__, True)
    else:
        expected = f.__wrapped__(True)
        actual = f(True)
        assert type(actual) is type(expected)
        if type(actual) is float:
            assert struct.pack("!d", actual) == struct.pack("!d", expected)
        else:
            assert actual == expected
    if source in ("N", "PAIR[1][0]") and expr in ("-x", "x ** 2", "x ** 2.0", "2.0 ** x"):
        assert counts(f) == (1, 1), f.compile_info()["reasons"]
    else:
        assert counts(f) == (2, 0) and any(w.category is CompileWarning for w in recwarn)


def test_true_division_once_rounded_and_fallible(tmp_path):
    f = module(
        tmp_path,
        """@choose
def ratio(x: int,y: int) -> float:
    return x / y
""",
    )["ratio"]
    assert f(1, 2) == 0.5
    overflow = (1 << 1024) - (1 << 970)
    values = [
        (0, -3),
        (2**2000, 2**1999),
        (overflow - 1, 1),
        (-1, 2**1111),
        (2**80 + 2**27 + 1, 2**80),
        (0, 0),
        (1, 0),
        (overflow, 1),
        (-overflow, 1),
    ]
    for a, b in values:
        if b == 0 or abs(a) >= overflow * abs(b):
            assert error(f, a, b) == error(f.__wrapped__, a, b)
        else:
            assert struct.pack("!d", f(a, b)) == struct.pack("!d", a / b)
    assert counts(f) == (5, len(values) - 4)
    assert f.compile_info()["replays"] == 4
    assert f(7, 2) == f.__wrapped__(7, 2) == 3.5 and counts(f) == (6, len(values) - 4)


def test_local_write_and_fault_retry_only_in_python(tmp_path, monkeypatch):
    built = []

    def instrument(text, python):
        # Make the fault depend on the write. A missing or duplicate write changes the key.
        built.append(text)
        return specialization(text, python)

    specialization = _rs.specialization
    monkeypatch.setattr("carnelian.compiling.native.specialization", instrument)
    f = module(
        tmp_path,
        """@choose
def read(d: dict[str,int],key: str):
    out=[0]*1
    out[0]=out[0]+1
    if out[0]==1:
        return d[key]+1
    return 0
""",
    )["read"]
    assert f({"a": 1}, "a") == 2
    key = "".join(["missing", " key"])
    original = error(f.__wrapped__, {}, key)
    calls = []

    def observe(frame, event, arg):
        if event == "call" and frame.f_code is f.__wrapped__.__code__:
            calls.append(frame.f_code)

    before = sys.getprofile()
    try:
        sys.setprofile(observe)
        got = error(f, {}, key)
    finally:
        sys.setprofile(before)
    assert got == original and got[0] is KeyError and got[1][0] is key
    assert len(calls) == 1 and counts(f) == (2, 0) and len(built) == 1
    assert f.compile_info()["replays"] == 1
    assert f({"a": 10}, "a") == 11 and counts(f) == (2, 1)


def test_index_assignment_and_read_order(tmp_path):
    f = module(
        tmp_path,
        """@choose
def assign(items:list[int], i:int,j:int, divisor:int) -> int:
    row=[0]*2
    row[i],row[j]=items[j]+1,4//divisor
    return row[-1]
""",
    )["assign"]
    assert f([1], 0, 0, 1) == 0
    assert f([2, 3], 0, -1, -3) == -2
    for args in [
        ([], 2, 0, 0),
        ([2], 2, 0, 0),
        ([2], 2, 0, 1),
        ([2], 2**100, 0, 1),
        ([2], 2, -(2**100), 1),
    ]:
        assert error(f, *args) == error(f.__wrapped__, *args)
    assert counts(f) == (6, 1) and f.compile_info()["replays"] == 4


def test_ragged_rows_can_finish_or_replay_but_aliases_stay_in_python(tmp_path):
    f = module(
        tmp_path,
        """@choose
def diagonals(rows:list[list[int]]) -> int:
    total=0
    for i in range(len(rows)):
        total += rows[i][i]
    return total
""",
    )["diagonals"]
    assert f([[2]]) == 2 and f([[1, 2], [3, 4]]) == 5
    assert error(f, [[1], [3]]) == error(f.__wrapped__, [[1], [3]])
    assert f.compile_info()["replays"] == 1
    assert f([[1], [3, 4]]) == 5
    with pytest.warns(CompileWarning):
        row = [10, 20]
        assert f([row, row]) == 30
    assert f([[4]]) == 4 and counts(f) == (3, 3)


def test_slice_values_and_unicode_classification(tmp_path):
    f = module(
        tmp_path,
        """@choose
def parts(text:str,stop:int) -> list[str]:
    result=[]
    for c in text:
        if c.isalnum():
            result.append(text[:stop])
    return result
""",
    )["parts"]
    text = "".join(["aa", "bc"])
    assert f(text, 2) == ["aa"] * 4
    assert f(text, 100) == [text] * 4
    assert f(text, 2**100) == [text] * 4
    with pytest.warns(CompileWarning):
        for _ in range(12):
            assert f("ª\u0345", 2) == f.__wrapped__("ª\u0345", 2) == ["ª\u0345"]
    assert f(text, 3) == f.__wrapped__(text, 3) == ["aab"] * 4
    assert counts(f) == (13, 3) and f.compile_info()["replays"] == 0

    # The cold call still observes types when its text cannot use this specialization.
    other = select(f.__wrapped__, submit)
    assert other("ª\u0345", 2) == f.__wrapped__("ª\u0345", 2)
    assert other(text, 3) == f.__wrapped__(text, 3)
    assert counts(other) == (1, 1) and other.compile_info()["replays"] == 0


@pytest.mark.parametrize(
    "body",
    [
        "return 450 + 2",
        "for item in xs:\n        return item\n    return 0",
        "a=1\n    for _ in range(2):\n        if a>1: return a\n        a=x\n    return 0",
        "z=[0]*2\n    a=x+1\n    z[0]=a\n    z[1]=a\n    return z",
        "z=[0]*2\n    z[0]=x+1\n    z[1]=z[0]\n    return z",
    ],
)
def test_immutable_results_and_repeated_elements(tmp_path, body):
    result = "list[int]" if "return z" in body else "int"
    f = module(tmp_path, f"@choose\ndef value(xs:list[int],x:int)->{result}:\n    {body}\n")[
        "value"
    ]
    large = int("10001")
    expected = f([large], large)
    value = f([large], large)
    assert type(value) is type(expected) and value == expected
    assert counts(f) == (1, 1)


@pytest.mark.parametrize(
    "hint, value",
    [
        ("list[int]", [1]),
        ("dict[str,int]", {"a": 42}),
        ("tuple[int,tuple[list[int],int]]", (1, ([4], 2))),
    ],
)
def test_mutable_input_is_not_copied_into_a_result(tmp_path, hint, value):
    f = module(tmp_path, f"@choose\ndef echo(x:{hint}):\n    return x\n")["echo"]
    with pytest.warns(CompileWarning):
        assert f(value) is value
    assert f(value) is value and counts(f) == (2, 0)


def test_literal_list_of_tuple_values(tmp_path):
    f = module(
        tmp_path,
        """@choose
def collect(x:tuple[int,float,str],y:tuple[int,float,str]):
    other=x
    return [x,other,y]
""",
    )["collect"]
    x = (2**128, -0.0, "café")
    y = (19, 3.0, "中")
    assert f(x, y) == [x, x, y]
    out = f(x, y)
    assert type(out) is list and out == [x, x, y]
    assert all(type(t) is tuple for t in out)
    assert struct.pack("!d", out[1][1]) == struct.pack("!d", -0.0)
    assert counts(f) == (1, 1)


@pytest.mark.parametrize(
    "body",
    [
        "item, n = xs, n\n    return item if n else [1]",
        "item = [1]\n    for i in range(n):\n        if i:\n            return item\n"
        "        item = xs\n    return item",
    ],
)
def test_returned_reference_survives_unpacking_and_loop_back_edges(tmp_path, body):
    f = module(tmp_path, f"@choose\ndef pick(n:int, xs:list[int]):\n    {body}\n")["pick"]
    xs = [7]
    with pytest.warns(CompileWarning):
        assert f(0, xs) == [1]
    assert f(2, xs) is xs and counts(f) == (2, 0)


@pytest.mark.parametrize(
    "body", ["return 1 if i else 1.5", "if i:\n        return 1\n    return 1.5"]
)
def test_observed_float_is_not_a_cast(tmp_path, body):
    f = module(tmp_path, f"@choose\ndef pick(i:int):\n    {body}\n")["pick"]
    with pytest.warns(CompileWarning):
        assert f(0) == 1.5
    actual = f(1)
    assert type(actual) is int and actual == 1


@pytest.mark.parametrize("expression", ["str(x)", "repr(x)", "f'{x}'", "int(x)"])
def test_decimal_limit_is_checked_at_call_time(tmp_path, expression):
    f = module(tmp_path, f"@choose\ndef convert(x):\n    return {expression}\n")["convert"]
    parsing = expression == "int(x)"
    small, large = ("7", "9" * 641) if parsing else (7, 10**640)
    assert f(small) == f(small) == f.__wrapped__(small)
    previous = sys.get_int_max_str_digits()
    try:
        sys.set_int_max_str_digits(640)
        assert error(f, large) == error(f.__wrapped__, large)
    finally:
        sys.set_int_max_str_digits(previous)
    assert counts(f) == (2, 1) and f.compile_info()["replays"] == 1


def test_repeated_row_alias_cannot_escape(tmp_path):
    f = module(
        tmp_path,
        """@choose
def collect(n:int)->list[list[int]]:
    items=[]
    row=[]
    for i in range(n):
        row.append(i)
        items.append(row)
    return items
""",
    )["collect"]
    with pytest.warns(CompileWarning):
        assert f(1) == [[0]]
    out = f(2)
    assert out[0] is out[1] and counts(f) == (2, 0)


@pytest.mark.parametrize("op", ["min", "max"])
def test_empty_extremum_has_this_interpreters_message(tmp_path, op):
    f = module(tmp_path, f"@choose\ndef pick(xs: list[float]):\n    return {op}(xs)\n")["pick"]
    assert f([1.0]) == 1.0
    assert error(f, []) == error(f.__wrapped__, [])
    assert counts(f) == (2, 0) and f.compile_info()["replays"] == 1
    assert f([2.0, 2.0]) == 2.0 and counts(f) == (2, 1)


@pytest.mark.parametrize("op", ["in", "not in"])
def test_out_of_range_byte_keeps_python_error(tmp_path, op):
    f = module(tmp_path, f"@choose\ndef test(i, data):\n    return i {op} data\n")["test"]
    with pytest.warns(CompileWarning):
        assert f(97, b"a") is (op == "in")
    for index in (-1, 256, 2**90):
        assert error(f, index, b"a") == error(f.__wrapped__, index, b"a")
    assert counts(f) == (4, 0)


@pytest.mark.parametrize("op", ["and", "or"])
def test_short_circuit_preserves_selected_type(tmp_path, op):
    f = module(tmp_path, f"@choose\ndef choose_one(x, y):\n    return x {op} y\n")["choose_one"]
    with pytest.warns(CompileWarning):
        f(1.0, 1)
    for x in (1.0, -0.0, 0.0, float("inf")):
        expected = f.__wrapped__(x, 1)
        actual = f(x, 1)
        assert type(actual) is type(expected) and actual == expected
        if type(actual) is float:
            assert struct.pack("!d", actual) == struct.pack("!d", expected)
    assert counts(f) == (5, 0)


@pytest.mark.parametrize(
    ("successes", "stops", "disabled"), [(0, 3, False), (0, 4, True), (12, 4, False), (11, 4, True)]
)
def test_replay_threshold_per_signature(tmp_path, successes, stops, disabled):
    f = module(
        tmp_path,
        """@choose
def root(x):
    return x ** 0.5
""",
    )["root"]
    assert f(4.0) == f.__wrapped__(4.0) == 2.0
    for _ in range(successes):
        assert f(9.0) == f.__wrapped__(9.0) == 3.0
    for _ in range(stops):
        expected = f.__wrapped__(-4.0)
        actual = f(-4.0)
        assert type(actual) is complex and actual == expected
    info = f.compile_info()
    (route,) = info["signatures"].values()
    assert (route["native_calls"], route["replays"]) == (successes, stops)
    assert (route["state"] == "python") is disabled
    assert bool(route["reason"]) is disabled
    assert f(16.0) == f.__wrapped__(16.0) == 4.0
    assert f.compile_info()["native_calls"] == successes + int(not disabled)
    assert f(25) == f(25) == f.__wrapped__(25) == 5.0
    assert f.compile_info()["native_calls"] == successes + int(not disabled) + 1


def test_raise_replays_outside_stop_handler_with_original_arguments(tmp_path):
    f = module(
        tmp_path,
        """@choose
def ratio(x:int, /, *, factor:int=1):
    if x < 0:
        raise ValueError('bad argument', x, factor)
    return factor // x
""",
    )["ratio"]
    assert f(2, factor=6) == 3 and f(3, factor=12) == 4
    with pytest.raises(ValueError) as caught:
        f(-3, factor=7)
    assert caught.value.args == ("bad argument", -3, 7)
    assert caught.value.__context__ is None
    assert error(f, 0) == error(f.__wrapped__, 0)
    assert f(5, factor=10) == f.__wrapped__(5, factor=10) == 2
    assert counts(f) == (3, 2) and f.compile_info()["replays"] == 2


def test_read_only_module_data_guards_contents_and_binding(tmp_path):
    scope = module(
        tmp_path,
        """TABLE = [[2], [4]]
COST = {'a': 1, 'b': 3}
@choose
def value(i:int):
    return TABLE[i][0] + COST['a']
""",
    )
    f = scope["value"]
    assert f(0) == 3 and f(1) == 5
    table = scope["TABLE"]
    with pytest.warns(CompileWarning):
        table[1][0] = 20
        assert f(1) == f.__wrapped__(1) == 21
        table[1][0] = 4
        scope["COST"]["a"] = 8
        assert f(0) == f.__wrapped__(0) == 10
        scope["COST"]["a"] = 1
        scope["TABLE"] = [[2], [4]]
        assert f(0) == f.__wrapped__(0) == 3
    scope["TABLE"] = table
    assert f(0) == 3 and counts(f) == (4, 2)


def test_helper_cannot_write_to_a_module_object_before_replay(tmp_path):
    scope = module(
        tmp_path,
        """TABLE = [[2], [4]]
def modify(row):
    row.append(1)
    return 1
@choose
def read(i, items:dict[str,int]):
    return modify(TABLE[i]) + items['missing']
""",
    )
    f = scope["read"]
    with pytest.warns(CompileWarning):
        assert f(0, {"missing": 2}) == 3
        with pytest.raises(KeyError) as caught:
            f(1, {})
    assert caught.value.args == ("missing",) and scope["TABLE"] == [[2, 1], [4, 1]]
    assert counts(f) == (2, 0) and f.compile_info()["replays"] == 0


def test_external_write_prevents_compilation(tmp_path):
    f = module(
        tmp_path,
        """@choose
def write(out:list[int],items:dict[str,int],key:str):
    out.append(1)
    return items[key]+1
""",
    )["write"]
    out = []
    with pytest.warns(CompileWarning):
        assert f(out, {"x": 3}, "x") == 4
    with pytest.raises(KeyError):
        f(out, {}, "x")
    assert out == [1, 1] and counts(f) == (2, 0)
