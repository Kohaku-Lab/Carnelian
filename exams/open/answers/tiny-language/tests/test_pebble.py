"""Comprehensive test suite for the Pebble interpreter."""

from pathlib import Path
import re
import subprocess
import pytest

ROOT = Path(__file__).resolve().parents[2]
GIVEN_DIR = ROOT / "given" / "examples"


def find_pebble_exe() -> Path:
    release_exe = ROOT / "work" / "pebble.exe"
    if release_exe.exists():
        return release_exe
    target_release = ROOT / "work" / "pebble" / "target" / "release" / "pebble.exe"
    if target_release.exists():
        return target_release
    return ROOT / "work" / "pebble" / "target" / "debug" / "pebble.exe"


def run_file(path: Path) -> tuple[int, str, str]:
    exe = find_pebble_exe()
    res = subprocess.run(
        [str(exe), str(path)],
        capture_output=True,
        timeout=20,
    )
    # Decode raw bytes without universal-newline mangling of \r inside strings;
    # normalize only Windows CRLF line terminators (\r\n -> \n) outside raw \r tests.
    stdout = res.stdout.decode("utf-8")
    stderr = res.stderr.decode("utf-8")
    return res.returncode, stdout, stderr


def run_code(tmp_path: Path, code: str) -> tuple[int, str, str]:
    script = tmp_path / "test.pbl"
    script.write_text(code, encoding="utf-8")
    return run_file(script)


def norm_newlines(s: str) -> str:
    return s.replace("\r\n", "\n")


def assert_ok(tmp_path: Path, code: str, expected_stdout: str):
    rc, stdout, stderr = run_code(tmp_path, code)
    assert rc == 0, f"Unexpected failure (rc={rc}):\nstderr:\n{stderr}\nstdout:\n{stdout}"
    assert norm_newlines(stdout) == expected_stdout
    assert stderr == ""


def assert_err(tmp_path: Path, code: str, expected_line: int | None = None):
    rc, stdout, stderr = run_code(tmp_path, code)
    assert rc != 0, f"Expected non-zero exit, got 0.\nstdout:\n{stdout}"
    assert stderr.strip() != "", "Expected error diagnostic on stderr"
    if expected_line is not None:
        assert f"line {expected_line}" in stderr, (
            f"Expected 'line {expected_line}' in stderr, got:\n{stderr}"
        )
    else:
        assert re.search(r"line \d+", stderr), f"Expected 'line <N>' in stderr, got:\n{stderr}"


# --- 1. Given examples & CLI ---

def test_given_basics():
    rc, stdout, stderr = run_file(GIVEN_DIR / "basics.pbl")
    expected = (GIVEN_DIR / "basics.out").read_text(encoding="utf-8")
    assert rc == 0
    assert norm_newlines(stdout) == expected
    assert stderr == ""


def test_given_closures():
    rc, stdout, stderr = run_file(GIVEN_DIR / "closures.pbl")
    expected = (GIVEN_DIR / "closures.out").read_text(encoding="utf-8")
    assert rc == 0
    assert norm_newlines(stdout) == expected
    assert stderr == ""


def test_given_error_demo():
    rc, stdout, stderr = run_file(GIVEN_DIR / "error_demo.pbl")
    assert rc != 0
    assert "line 4" in stderr


def test_cli_missing_file(tmp_path: Path):
    rc, stdout, stderr = run_file(tmp_path / "does_not_exist.pbl")
    assert rc != 0
    assert stderr.strip() != ""


def test_cli_wrong_arg_count():
    exe = find_pebble_exe()
    res0 = subprocess.run([str(exe)], capture_output=True)
    assert res0.returncode != 0
    assert res0.stderr.decode("utf-8").strip() != ""
    res2 = subprocess.run([str(exe), "a.pbl", "b.pbl"], capture_output=True)
    assert res2.returncode != 0
    assert res2.stderr.decode("utf-8").strip() != ""


# --- 2. Lexical structure ---

def test_empty_and_comment_only_programs(tmp_path: Path):
    assert_ok(tmp_path, "", "")
    assert_ok(tmp_path, "# just a comment", "")
    assert_ok(tmp_path, "\n\n;;;  # comment\n ; \n", "")


def test_comments_semicolons_blank_lines(tmp_path: Path):
    code = """
    # leading comment
    ;;;
    let a = 1; let b = 2;;;
    # middle comment
    print(a + b) # trailing comment"""
    assert_ok(tmp_path, code, "3\n")


def test_newlines_inside_delims_and_before_brace_else(tmp_path: Path):
    code = """
    let x = (
        1 +
        2 *
        3
    )
    let xs = [
        10,
        20,
        30
    ]
    if x == 7
    {
        print("yes")
    }
    else
    {
        print("no")
    }

    if false
    {
        print(1)
    }
    # comment before else
    else if true
    {
        print(xs[1])
    }
    else
    {
        print(3)
    }

    let f = fn(a,
               b)
    {
        let s = a + b
        return s
    }
    print(f(
        4,
        5
    ))
    let fns = [
        fn(n) {
            let m = n * 2
            return m
        }
    ]
    print(fns[0](6))
    """
    assert_ok(tmp_path, code, "yes\n20\n9\n12\n")


def test_crlf_line_endings_and_line_numbers(tmp_path: Path):
    code = "let a = 1\r\nlet b = 0\r\nprint(a / b)\r\n"
    script = tmp_path / "crlf.pbl"
    script.write_bytes(code.encode("utf-8"))
    rc, stdout, stderr = run_file(script)
    assert rc != 0
    assert "line 3" in stderr


def test_string_escapes_and_formatting(tmp_path: Path):
    code = r'''
    let s = "a\nb\tc\rd\"e\\f"
    print(s)
    print([s])
    print(str([1, "x\ny\tz\r\"\\", true, false, null, print]))
    print([["a\"b\\c"]])
    '''
    expected = (
        'a\nb\tc\rd"e\\f\n'
        '["a\\nb\\tc\\rd\\"e\\\\f"]\n'
        '[1, "x\\ny\\tz\\r\\"\\\\", true, false, null, <fn>]\n'
        '[["a\\"b\\\\c"]]\n'
    )
    assert_ok(tmp_path, code, expected)


def test_unterminated_string_error(tmp_path: Path):
    assert_err(tmp_path, 'let a = 1\nlet b = "hello\nprint(a)\n', expected_line=2)
    assert_err(tmp_path, 'let a = "unterminated', expected_line=1)
    assert_err(tmp_path, 'let a = "trailing\\', expected_line=1)


def test_invalid_escape_error(tmp_path: Path):
    assert_err(tmp_path, 'let a = 1\nlet b = "bad\\q"\n', expected_line=2)
    assert_err(tmp_path, 'let a = "bad\\x41"\n', expected_line=1)
    assert_err(tmp_path, 'let a = "bad\\0"\n', expected_line=1)


def test_syntax_errors_with_line_numbers(tmp_path: Path):
    assert_err(tmp_path, "let a = 1 let b = 2\n", expected_line=1)
    assert_err(tmp_path, "if true { print(1) } print(2)\n", expected_line=1)
    assert_err(tmp_path, "let x = @\n", expected_line=1)
    assert_err(tmp_path, "let x = !true\n", expected_line=1)
    assert_err(tmp_path, "let x = 1.5\n", expected_line=1)
    assert_err(tmp_path, "let x = (1 + 2\n", expected_line=2)
    assert_err(tmp_path, "let x = [1, 2\n", expected_line=2)
    assert_err(tmp_path, "if true {\n    let a = 1\n", expected_line=3)
    assert_err(tmp_path, "let if = 1\n", expected_line=1)
    assert_err(tmp_path, "1 = 2\n", expected_line=1)
    assert_err(tmp_path, "fn f() { return 1 }\nf() = 2\n", expected_line=2)
    assert_err(tmp_path, "let x = 1 +\n2\n", expected_line=1)
    assert_err(tmp_path, "if true { print(1) }; else { print(2) }\n", expected_line=1)
    assert_err(tmp_path, "else { print(1) }\n", expected_line=1)
    assert_err(tmp_path, "let xs = [, 1]\n", expected_line=1)
    assert_err(tmp_path, "let xs = [1, , 2]\n", expected_line=1)


# --- 3. Operators, precedence, 64-bit arithmetic ---

def test_precedence_and_associativity(tmp_path: Path):
    code = """
    fn five() { return 5 }
    let arr = [10, 20]
    print(1 + 2 * 3)
    print((1 + 2) * 3)
    print(10 - 3 - 2)
    print(20 / 4 / 2)
    print(-2 * 3)
    print(--5, ---5)
    print(-five(), -arr[1])
    print(not false and true)
    print(not true or false)
    print(not 1 == 2)
    print(1 + 2 == 3 and 4 * 2 > 7)
    print(false or true and false)
    print(true or false and false)
    """
    assert_ok(
        tmp_path,
        code,
        "7\n9\n5\n2\n-6\n5 -5\n-5 -20\ntrue\nfalse\ntrue\ntrue\nfalse\ntrue\n",
    )


def test_truncating_div_and_mod(tmp_path: Path):
    code = """
    fn check(a, b) {
        let q = a / b
        let r = a % b
        print(q, r, a == q * b + r)
    }
    check(7, 2)
    check(-7, 2)
    check(7, -2)
    check(-7, -2)
    check(0, 5)
    check(-9, 3)
    """
    expected = (
        "3 1 true\n"
        "-3 -1 true\n"
        "-3 1 true\n"
        "3 -1 true\n"
        "0 0 true\n"
        "-3 0 true\n"
    )
    assert_ok(tmp_path, code, expected)


def test_div_mod_by_zero_and_overflow(tmp_path: Path):
    assert_err(tmp_path, "let x = 1\nlet y = x / 0\n", expected_line=2)
    assert_err(tmp_path, "let x = 1 % 0\n", expected_line=1)
    assert_err(tmp_path, "let x = 9223372036854775807\nlet y = x + 1\n", expected_line=2)
    assert_err(tmp_path, "let x = -9223372036854775808\nlet y = x - 1\n", expected_line=2)
    assert_err(tmp_path, "let x = -9223372036854775808\nlet y = -x\n", expected_line=2)
    assert_err(tmp_path, "let x = -9223372036854775808\nlet y = x / -1\n", expected_line=2)
    assert_err(tmp_path, "let x = 1000000000000\nlet y = x * x\n", expected_line=2)
    assert_err(tmp_path, "let x = 9223372036854775808\n", expected_line=1)


def test_i64_min_literal_and_int_parse(tmp_path: Path):
    code = """
    let mn = -9223372036854775808
    let mx = 9223372036854775807
    print(mn, mx)
    print(int("-9223372036854775808") == mn)
    print(int("9223372036854775807") == mx)
    print(int("-0"), int("007"), int("000000000000000000000000001"), int(42))
    """
    assert_ok(tmp_path, code, "-9223372036854775808 9223372036854775807\ntrue\ntrue\n0 7 1 42\n")


def test_plus_str_and_list_non_mutating(tmp_path: Path):
    code = """
    print("foo" + "bar")
    let a = [1, 2]
    let b = [3, 4]
    let c = a + b
    push(c, 5)
    print(a, b, c)
    """
    assert_ok(tmp_path, code, "foobar\n[1, 2] [3, 4] [1, 2, 3, 4, 5]\n")


def test_operator_type_errors(tmp_path: Path):
    assert_err(tmp_path, 'let x = 1 + "a"\n', expected_line=1)
    assert_err(tmp_path, 'let x = "a" + 1\n', expected_line=1)
    assert_err(tmp_path, "let x = [1] + 2\n", expected_line=1)
    assert_err(tmp_path, 'let x = "a" - "b"\n', expected_line=1)
    assert_err(tmp_path, 'let x = "a" * 3\n', expected_line=1)
    assert_err(tmp_path, "let x = true + true\n", expected_line=1)
    assert_err(tmp_path, "let x = -true\n", expected_line=1)
    assert_err(tmp_path, 'let x = 1 < "2"\n', expected_line=1)
    assert_err(tmp_path, "let x = true < false\n", expected_line=1)
    assert_err(tmp_path, "let x = null <= null\n", expected_line=1)
    assert_err(tmp_path, "let x = [1] < [2]\n", expected_line=1)


def test_equality_and_ordering(tmp_path: Path):
    code = """
    fn f() { return 1 }
    fn g() { return 1 }
    let f2 = f
    print(1 == 1, 1 == "1", null == null, null == false, true == 1)
    print([1, [2, "a"]] == [1, [2, "a"]], [1, 2] != [1, 3])
    print(f == f, f == f2, f == g, print == print, print == len)
    print(1 < 2, 2 <= 2, 3 > 2, 2 >= 3)
    print("abc" < "abd", "a" <= "a", "b" > "a", "a" >= "b")
    """
    assert_ok(
        tmp_path,
        code,
        "true false true false false\n"
        "true true\n"
        "true true false true false\n"
        "true true true false\n"
        "true true true false\n",
    )


def test_strict_bool_and_short_circuit(tmp_path: Path):
    code = """
    let calls = 0
    fn side() {
        calls = calls + 1
        return true
    }
    print(false and side(), calls)
    print(true or side(), calls)
    print(false and 123)
    print(true or "not a bool")
    print(true and side(), calls)
    print(false or side(), calls)
    """
    assert_ok(tmp_path, code, "false 0\ntrue 0\nfalse\ntrue\ntrue 1\ntrue 2\n")

    assert_err(tmp_path, "if 1 { print(1) }\n", expected_line=1)
    assert_err(tmp_path, 'while "" { print(1) }\n', expected_line=1)
    assert_err(tmp_path, "let x = not null\n", expected_line=1)
    assert_err(tmp_path, "let x = 1 and true\n", expected_line=1)
    assert_err(tmp_path, "let x = true and 1\n", expected_line=1)
    assert_err(tmp_path, "let x = 0 or false\n", expected_line=1)
    assert_err(tmp_path, "let x = false or 0\n", expected_line=1)


# --- 4. Indexing, mutation, built-ins, Unicode ---

def test_indexing_and_mutation(tmp_path: Path):
    code = """
    let m = [[1, 2], [3, 4]]
    m[1][0] = 99
    print(m)
    fn get_row(mat, i) { return mat[i] }
    get_row(m, 0)[1] = 88
    print(m)
    let alias = m[0]
    push(alias, 77)
    print(m[0])
    # Evaluation order: target, index, value
    let xs2 = [10, 20]
    let idx = 0
    fn bump() { idx = 1; return 99 }
    xs2[idx] = bump()
    print(xs2)
    let s = "héllo🌍"
    print(len(s), s[0], s[1], s[5])
    print(slice(s, 1, 6))
    print(slice(s, 6, 6))
    print(len(""), slice("", 0, 0))
    let xs = [10, 20, 30, 40]
    let sub = slice(xs, 1, 3)
    sub[0] = 999
    print(xs, sub)
    print(pop(xs), xs)
    push(xs, 50)
    print(xs)
    print()
    """
    assert_ok(
        tmp_path,
        code,
        "[[1, 2], [99, 4]]\n"
        "[[1, 88], [99, 4]]\n"
        "[1, 88, 77]\n"
        "[99, 20]\n"
        "6 h é 🌍\n"
        "éllo🌍\n"
        "\n"
        "0 \n"
        "[10, 20, 30, 40] [999, 30]\n"
        "40 [10, 20, 30]\n"
        "[10, 20, 30, 50]\n"
        "\n",
    )


def test_indexing_and_builtin_errors(tmp_path: Path):
    assert_err(tmp_path, "let xs = [1, 2]\nprint(xs[-1])\n", expected_line=2)
    assert_err(tmp_path, "let xs = [1, 2]\nprint(xs[2])\n", expected_line=2)
    assert_err(tmp_path, 'let s = "ab"\nprint(s[2])\n', expected_line=2)
    assert_err(tmp_path, 'print(""[0])\n', expected_line=1)
    assert_err(tmp_path, 'let s = "ab"\ns[0] = "z"\n', expected_line=2)
    assert_err(tmp_path, "let xs = []\npop(xs)\n", expected_line=2)
    assert_err(tmp_path, 'int(" 12 ")\n', expected_line=1)
    assert_err(tmp_path, 'int("+12")\n', expected_line=1)
    assert_err(tmp_path, 'int("")\n', expected_line=1)
    assert_err(tmp_path, 'int("-")\n', expected_line=1)
    assert_err(tmp_path, 'int("123abc")\n', expected_line=1)
    assert_err(tmp_path, 'int("12.3")\n', expected_line=1)
    assert_err(tmp_path, 'int("9223372036854775808")\n', expected_line=1)
    assert_err(tmp_path, 'int("-9223372036854775809")\n', expected_line=1)
    assert_err(tmp_path, "int(true)\n", expected_line=1)
    assert_err(tmp_path, "slice([1, 2], -1, 1)\n", expected_line=1)
    assert_err(tmp_path, "slice([1, 2], 2, 1)\n", expected_line=1)
    assert_err(tmp_path, "slice([1, 2], 0, 3)\n", expected_line=1)
    assert_err(tmp_path, "len(123)\n", expected_line=1)
    assert_err(tmp_path, "len([1], [2])\n", expected_line=1)


# --- 5. Scoping, closures, recursion, mutual recursion ---

def test_block_scoping_and_shadowing(tmp_path: Path):
    code = """
    let x = 1
    if true {
        let x = x + 10
        print(x)
        if true {
            let x = x + 100
            print(x)
        }
        print(x)
    } else {
        let x = 999
        print(x)
    }
    print(x)

    fn shadow_outer() {
        let x = x + 5
        return x
    }
    print(shadow_outer(), x)
    """
    assert_ok(tmp_path, code, "11\n111\n11\n1\n6 1\n")


def test_closure_outlives_if_block(tmp_path: Path):
    code = """
    let f = null
    if true {
        let secret = 42
        f = fn() {
            secret = secret + 1
            return secret
        }
    }
    print(f(), f())
    """
    assert_ok(tmp_path, code, "43 44\n")


def test_while_fresh_block_scope_closures(tmp_path: Path):
    code = """
    let getters = []
    let incers = []
    let i = 0
    while i < 4 {
        let v = i * 10
        push(getters, fn() { return v })
        push(incers, fn() { v = v + 1 })
        i = i + 1
    }
    incers[1]()
    incers[1]()
    incers[3]()
    print(getters[0](), getters[1](), getters[2](), getters[3]())
    """
    assert_ok(tmp_path, code, "0 12 20 31\n")


def test_deep_nested_closures_and_param_capture(tmp_path: Path):
    code = """
    fn make_acc(init) {
        return fn(step) {
            return fn() {
                init = init + step
                return init
            }
        }
    }
    let f = make_acc(100)(5)
    print(f(), f(), f())
    print(fn(a, b) { return a * b }(6, 7))
    fn(msg) { print(msg) }("iife")
    """
    assert_ok(tmp_path, code, "105 110 115\n42\niife\n")


def test_higher_order_functions(tmp_path: Path):
    code = """
    fn map(xs, f) {
        let out = []
        let i = 0
        while i < len(xs) {
            push(out, f(xs[i]))
            i = i + 1
        }
        return out
    }
    fn reduce(xs, init, f) {
        let acc = init
        let i = 0
        while i < len(xs) {
            acc = f(acc, xs[i])
            i = i + 1
        }
        return acc
    }
    let nums = [1, 2, 3, 4, 5]
    let sq = map(nums, fn(x) { return x * x })
    print(sq)
    print(reduce(sq, 0, fn(a, b) { return a + b }))
    """
    assert_ok(tmp_path, code, "[1, 4, 9, 16, 25]\n55\n")


def test_mutual_recursion_top_level_and_local(tmp_path: Path):
    code = """
    fn is_even(n) {
        if n == 0 { return true }
        return is_odd(n - 1)
    }
    fn is_odd(n) {
        if n == 0 { return false }
        return is_even(n - 1)
    }
    print(is_even(10), is_odd(10), is_even(7), is_odd(7))

    fn test_local() {
        fn a(n) {
            if n <= 0 { return 0 }
            return 1 + b(n - 1)
        }
        fn b(n) {
            if n <= 0 { return 0 }
            return 2 + a(n - 1)
        }
        return a(6)
    }
    print(test_local())

    let fact = fn(n) {
        if n <= 1 { return 1 }
        return n * fact(n - 1)
    }
    print(fact(6))
    """
    assert_ok(tmp_path, code, "true false false true\n9\n720\n")


def test_return_semantics(tmp_path: Path):
    code = """
    fn bare() {
        return
        print("unreachable")
    }
    fn falloff() {
        let x = 1
    }
    fn early(n) {
        let i = 0
        while i < n {
            if i == 3 {
                return i * 10
            }
            i = i + 1
        }
        return -1
    }
    print(bare(), falloff(), early(10), early(2))
    """
    assert_ok(tmp_path, code, "null null 30 -1\n")


def test_builtin_shadowing_reassignment_and_first_class(tmp_path: Path):
    code = """
    let f = len
    print(f("hello"), f([1, 2, 3]))
    if true {
        let len = 42
        print(len)
    }
    print(len("ok"))
    let orig_len = len
    len = fn(x) { return 999 }
    print(len("ok"), orig_len("ok"))
    """
    assert_ok(tmp_path, code, "5 3\n42\n2\n999 2\n")


def test_scope_and_function_errors(tmp_path: Path):
    # Duplicate let in same block
    assert_err(tmp_path, "let x = 1\nlet x = 2\n", expected_line=2)
    # Duplicate fn/let in same block
    assert_err(tmp_path, "fn f() {}\nlet f = 1\n", expected_line=2)
    # Duplicate parameter names
    assert_err(tmp_path, "fn f(a, a) { return a }\n", expected_line=1)
    assert_err(tmp_path, "let f = fn(x, y, x) { return x }\n", expected_line=1)
    # Let colliding with parameter in function body
    assert_err(tmp_path, "fn f(a) {\n    let a = 1\n}\n", expected_line=2)
    # Undeclared assignment / read / self-init
    assert_err(tmp_path, "x = 5\n", expected_line=1)
    assert_err(tmp_path, "print(nope)\n", expected_line=1)
    assert_err(tmp_path, "let x = x\n", expected_line=1)
    # Block-scoped var not visible outside block
    assert_err(tmp_path, "if true { let y = 1 }\nprint(y)\n", expected_line=2)
    assert_err(tmp_path, "let k = 0\nwhile k < 1 { let y = 1; k = 1 }\nprint(y)\n", expected_line=3)
    # Top-level return
    assert_err(tmp_path, "let x = 1\nreturn x\n", expected_line=2)
    assert_err(tmp_path, "if true {\n    return\n}\n", expected_line=2)
    # Wrong arity
    assert_err(tmp_path, "fn f(a, b) { return a + b }\nf(1)\n", expected_line=2)
    # Calling non-function
    assert_err(tmp_path, "let x = 10\nx(1)\n", expected_line=2)
    # Uninitialized forward reference called before declaration
    assert_err(tmp_path, "fn f() { return y }\nprint(f())\nlet y = 10\n", expected_line=1)


def test_cyclic_list_formatting_and_equality(tmp_path: Path):
    code = """
    let a = [1]
    push(a, a)
    print(a == a)
    print(str(a))
    """
    assert_ok(tmp_path, code, "true\n[1, [...]]\n")
    assert_err(tmp_path, "let a = []\npush(a, a)\nlet b = []\npush(b, b)\nprint(a == b)\n", expected_line=5)


def test_deep_recursion_and_overflow_protection(tmp_path: Path):
    code = """
    fn sum_down(n, acc) {
        if n == 0 { return acc }
        return sum_down(n - 1, acc + n)
    }
    print(sum_down(5000, 0))
    """
    assert_ok(tmp_path, code, "12502500\n")

    assert_err(tmp_path, "fn boom() {\n    return boom()\n}\nboom()\n", expected_line=2)


def test_recursive_edge_cases_reassignment_shadowing_and_captures(tmp_path: Path):
    # Reassigned recursive function must call the reassigned target
    code1 = """
    fn f(n) {
        if n <= 0 { return 0 }
        return 1 + f(n - 1)
    }
    let orig = f
    f = fn(n) { return 100 }
    print(orig(3))
    """
    assert_ok(tmp_path, code1, "101\n")

    # Parameter shadowing function name
    code2 = """
    fn f(f) {
        return f(10)
    }
    print(f(fn(x) { return x * 2 }))
    """
    assert_ok(tmp_path, code2, "20\n")

    # Recursive closure with captured outer variable (distinct instances)
    code3 = """
    fn make_rec(mult) {
        fn rec(n) {
            if n <= 0 { return 0 }
            return mult + rec(n - 1)
        }
        return rec
    }
    let r3 = make_rec(3)
    let r5 = make_rec(5)
    print(r3(4), r5(4))
    """
    assert_ok(tmp_path, code3, "12 20\n")

    # Recursive function with captured local variables in each frame
    code4 = """
    fn build(n) {
        if n == 0 { return [] }
        let x = n
        let rest = build(n - 1)
        push(rest, fn() { return x })
        return rest
    }
    let fs = build(3)
    print(fs[0](), fs[1](), fs[2]())
    """
    assert_ok(tmp_path, code4, "1 2 3\n")

    # Recursive wrong arity must still fail with line number
    assert_err(tmp_path, "fn f(a) {\n    return f(a, 1)\n}\nf(1)\n", expected_line=2)


def test_superinstruction_type_and_overflow_safety(tmp_path: Path):
    code = """
    let s1 = "foo"
    let s2 = "bar"
    s1 = s1 + s2
    print(s1)
    let l1 = [1, 2]
    let l2 = [3]
    l1 = l1 + l2
    print(l1)
    let a = "abc"
    let b = "abd"
    print(a < b, a <= b, b < a, a <= a)
    """
    assert_ok(tmp_path, code, "foobar\n[1, 2, 3]\ntrue true false true\n")

    assert_err(tmp_path, 'let x = "a"\nx = x + 1\n', expected_line=2)
    assert_err(tmp_path, 'let x = "a"\nprint(x < 1)\n', expected_line=2)
    assert_err(tmp_path, 'let x = "a"\nprint(x <= 1)\n', expected_line=2)
    assert_err(tmp_path, "let x = 9223372036854775807\nx = x + 1\n", expected_line=2)
    assert_err(tmp_path, "let x = -9223372036854775808\nx = x - 1\n", expected_line=2)
    assert_err(tmp_path, "let x = 9223372036854775807\nlet y = 1\nx = x + y\n", expected_line=3)
    assert_err(tmp_path, "let x = 0\nlet y = x - -9223372036854775808\n", expected_line=2)

