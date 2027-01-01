"""Rust numeric methods require an explicit width and preserve it across calls."""

import os
import struct
import subprocess
import sys
from pathlib import Path

import pytest
from test_run import run


def test_float_bits_and_byte_order(tmp_path: Path):
    """Independent big- and little-endian layouts include a set sign bit."""
    program = r"""def main():
    x: f64 = -0.0
    bits = x.to_bits()
    print(bits.to_be_bytes())
    print(bits, f64(-0.0).to_bits())
    print(f64.from_bits(bits))
    print(f64.from_be_bytes(b"\x3f\xf0\x00\x00\x00\x00\x00\x00"))
    print(f32(1.25).to_le_bytes())
    print(f32.from_bits(u32(1065353216)))
    print(i64(-7).to_be_bytes())
    print(u32.from_le_bytes(b"\x00\x01\x00\x00").leading_zeros())
"""
    expected = [
        struct.pack(">d", -0.0),
        f"{2**63} {2**63}",
        -0.0,
        1.0,
        struct.pack("<f", 1.25),
        1.0,
    ]
    expected.extend([struct.pack(">q", -7), 23])
    code, out, err = run(tmp_path, program)
    assert code == 0, err
    assert out.splitlines() == [str(value) for value in expected]


def test_display_keeps_unsigned_bits(tmp_path: Path):
    """Display never narrows an integer to a signed machine word, even through a name."""
    program = """def main():
    bits = f64(-0.0).to_bits()
    alias = bits
    print(str(bits), repr(bits), str(f64(-0.0).to_bits()), repr(f64(-0.0).to_bits()))
    print(f"{bits} {bits:x} {bits:>20} {bits:#020x} {bits:,}")
    print(f"{f64(-0.0).to_bits():x}", hex(bits), bin(bits), oct(bits))
    numbers = [bits, alias]
    pair = (bits, f64(-0.0).to_bits())
    print([bits], (bits, 1), numbers, pair, [pair])
    print(str([alias]), repr((alias, 1)), f"{numbers} {pair}")
    print(i16(-10), f"{i16(-10):x}", f"{i16(-10):04}")
    f = f32(0.1)
    print(f, f32(0.1), str(f), repr(f), f"{f}")
"""
    bits = 2**63
    x = struct.unpack("f", struct.pack("f", 0.1))[0]
    expected = [
        " ".join([str(bits)] * 4),
        f"{bits} {bits:x} {bits:>20} {bits:#020x} {bits:,}",
        f"{bits:x} {hex(bits)} {bin(bits)} {oct(bits)}",
        f"{[bits]} {(bits, 1)} {[bits, bits]} {(bits, bits)} {[(bits, bits)]}",
        f"{[bits]} {(bits, 1)} {[bits, bits]} {(bits, bits)}",
        "-10 -a -010",
        " ".join([str(x)] * 5),
    ]
    assert run(tmp_path, program) == (0, "\n".join(expected) + "\n", "")


def test_mixed_unsigned_spellings(tmp_path: Path):
    """A method result, an existing name and a constructor all retain the same width."""
    program = """def main():
    bits = f64(-0.0).to_bits()
    xs = [bits, u64(1)]
    ys = [u64(1), bits]
    print(xs, ys, [f64(-0.0).to_bits(), u64(1)])
    print(sorted([bits, u64(1)]))
    i = usize(3)
    print([i, usize(1)], [usize(2), i], [usize(3).wrapping_add(1), usize(0)])
    print(-i64(5), -i32(8), -u8(255), f"{f64(1.25):.2f}")
"""
    high = 2**63
    expected = f"{[high, 1]} {[1, high]} {[high, 1]}\n{[1, high]}\n"
    expected += "[3, 1] [2, 3] [4, 0]\n-5 -8 -255 1.25\n"
    assert run(tmp_path, program) == (0, expected, "")


def test_width_and_arithmetic(tmp_path: Path):
    """Methods retain storage widths; the usual arithmetic still widens."""
    program = """def ordinary(n: int, x: float):
    print(n, x)


def main():
    n: i64 = 7
    x: f64 = 1.0000000000000002
    ordinary(n, x)
    ordinary(i64(3), f64(4.25))
    print(n + 2, x + 0.0)
    print(u32(1).rotate_left(31).leading_zeros(), u8(255).wrapping_add(1))
    print(u8(255).overflowing_add(1), i16(32767).checked_add(1))
    print(u16(255).swap_bytes(), f64(9.0).sqrt(), f32(1.25).is_finite())
"""
    expected = "7 1.0000000000000002\n3 4.25\n9 1.0000000000000002\n0 0\n"
    expected += "(0, True) None\n65280 3.0 True\n"
    assert run(tmp_path, program) == (0, expected, "")


@pytest.mark.parametrize(
    ("value", "why"),
    [
        ("x.to_bits()", "f64(x).to_bits()"),
        ("n.rotate_left(1)", "i64(n).rotate_left(1)"),
        ("n.from_be_bytes(b'12345678')", "i64.from_be_bytes("),
        ("u32.from_be_bytes(b'abc')", "expected 4 bytes"),
        ("u32(1).wrapping_add(-1)", "u32"),
        ("u32(1).rotate_left()", "positional"),
    ],
)
def test_method_contracts(tmp_path: Path, value: str, why: str):
    """The checker explains the chosen width or the missing conversion."""
    program = f"def main():\n    x = 1.5\n    n = 5\n    print({value})\n"
    code, out, err = run(tmp_path, program)
    assert code == 1 and not out and why in err


def test_numeric_contexts(tmp_path: Path):
    """Use a returned number directly in the same contexts as a named one."""
    program = """def main():
    leading = u32(1).leading_zeros()
    print(leading == 31, u32(1).leading_zeros() == 31, u8(255).wrapping_add(1) == 0)
    print(f64(9.0).sqrt() > 2.0, i64(5).wrapping_add(1) < 10)
    print(f"{f64(9.0).sqrt():.2f} {u32(1).leading_zeros():04x} {i64(5).wrapping_add(1):>5}")
    print(hex(u32(1).leading_zeros()), abs(i64(-5).wrapping_neg()), round(f64(1.25).sqrt(), 1))
    print(int(f64(9.0).sqrt()), float(u32(1).leading_zeros()), divmod(u32(10).wrapping_sub(1), 4))
    print(pow(u32(2).wrapping_add(1), 3, 5), chr(u32(65).wrapping_add(1)))
    print(min(u32(1).leading_zeros(), 10))
    print(leading.rotate_left(1), u32(1).leading_zeros().rotate_left(1))
    print(f64.from_bits(f64(-0.0).to_bits()))
"""
    expected = "True True True\nTrue True\n3.00 001f     6\n0x1f 5 1.1\n"
    expected += "3 31.0 (2, 1)\n2 B\n10\n62 62\n-0.0\n"
    assert run(tmp_path, program) == (0, expected, "")


@pytest.mark.parametrize("ty", ["f32", "f64"])
def test_float_initializer_hint(tmp_path: Path, ty: str):
    """A missing float field is initialized with a floating literal."""
    program = f"class Meter:\n    value: {ty}\n\n    def __init__(self):\n        return\n"
    code, out, err = run(tmp_path, program)
    assert code == 1 and not out and "self.value = 0.0" in err


def test_target_byte_count(tmp_path: Path):
    """The target can differ from the host. Only usize byte conversions need Cargo."""
    file = tmp_path / "example.crn"
    command = [sys.executable, "-m", "carnelian", "check", str(file)]
    env = dict(os.environ, CARGO_BUILD_TARGET="wasm32-unknown-unknown")
    env.pop("CARGO_CFG_TARGET_POINTER_WIDTH", None)
    file.write_text('def main():\n    print(usize.from_be_bytes(b"12345678"))\n')
    result = subprocess.run(command, env=env, capture_output=True, text=True)
    assert result.returncode == 1 and "expected 4 bytes, got 8" in result.stderr

    file.write_text('def main():\n    print(usize.from_be_bytes(b"1234"))\n')
    subprocess.run(command, env=env, check=True)
    env.pop("CARGO_BUILD_TARGET")
    env.pop("CARGO", None)
    env["PATH"] = ""
    result = subprocess.run(command, env=env, capture_output=True, text=True)
    assert result.returncode == 1 and "cannot find `cargo`" in result.stderr
    assert "example.crn:2:" in result.stderr
    file.write_text('def main():\n    print(u32.from_be_bytes(b"1234"), usize(2).count_ones())\n')
    subprocess.run(command, env=env, check=True)


def test_dynamic_byte_count(tmp_path: Path):
    """A byte slice of unknown length goes through the existing array check."""
    program = """def read(data: bytes) -> int:
    return u32.from_be_bytes(data)


def main():
    print(read(b"abc"))
"""
    code, out, err = run(tmp_path, program)
    assert code != 0 and not out and "4 bytes" in err
