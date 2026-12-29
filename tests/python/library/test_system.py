"""Other programs, digests, UUIDs and secrets, as the modules of Python have them."""

import hashlib
import hmac
import os
import posixpath
import secrets
import subprocess
import sys
import uuid
import zlib
from pathlib import Path, PurePosixPath

from programs import lines

PROCESS = """
from std.process import ProcessError, run


def main():
    for argv, given, extra_val, use_cwd in CASES:
        env_map = {"CARN_EXTRA": extra_val} if extra_val != "" else None
        where = WORK_DIR if use_cwd else None
        out = run(argv, input=given, cwd=where, env=env_map) or stop
        print(out.code, out.stdout.hex(), out.stderr.hex())
        print((out.stdout_text() or stop).replace("\\n", "|"))
        print((out.stderr_text() or stop).replace("\\n", "|"))
        try:
            out.check()
            print("ok")
        except ProcessError as error:
            print(f"err:{error.code}:{error.stderr.hex()}")
"""


def test_process_runs_as_in_python(folder: Path):
    py = sys.executable
    echo_args = "import sys; print('|'.join(sys.argv[1:]))"
    echo_io = (
        "import os, sys; "
        "data = sys.stdin.buffer.read(); "
        "sys.stdout.buffer.write(data + b'\\n' + os.environ.get('CARN_EXTRA', '').encode()); "
        "sys.stderr.buffer.write(b'note:' + data)"
    )
    print_cwd = "import os; print(os.getcwd())"
    fail_code = "import sys; sys.stderr.write('failed\\n'); sys.exit(7)"
    neg_code = "import sys; sys.stderr.write('neg\\n'); sys.exit(-1)"

    cases = [
        ([py, "-c", echo_args, "a b", 'c"d', "e'f", "g;h|i"], b"", "", False),
        ([py, "-c", echo_io], b"hello world", "extra-value", False),
        ([py, "-c", print_cwd], b"", "", True),
        ([py, "-c", fail_code], b"", "", False),
        ([py, "-c", neg_code], b"", "", False),
    ]

    wanted = []
    for argv, given, extra_val, use_cwd in cases:
        env_map = {**os.environ, "CARN_EXTRA": extra_val} if extra_val else None
        where = str(folder) if use_cwd else None
        ran = subprocess.run(argv, input=given, cwd=where, env=env_map, capture_output=True)
        wanted.append(f"{ran.returncode} {ran.stdout.hex()} {ran.stderr.hex()}")
        for stream in (ran.stdout, ran.stderr):
            text = stream.decode().replace("\r\n", "\n").replace("\r", "\n")
            wanted.append(text.replace("\n", "|"))
        wanted.append("ok" if ran.returncode == 0 else f"err:{ran.returncode}:{ran.stderr.hex()}")

    assert lines(folder, PROCESS, cases=cases, work_dir=str(folder)) == wanted


HASHLIB = """
from std.hashlib import Sha256, crc32, file_sha256, hmac_sha256, md5, sha1, sha256, sha512


def _make(length: int) -> bytes:
    return bytes([(at * 37 + 13) % 256 for at in range(length)])


def main():
    for size in SIZES:
        data = _make(size)
        key = _make(size % 80)
        h = Sha256()
        for at in range(0, len(data), 17):
            h.update(data[at : at + 17])
        assert h.digest() == sha256(data).digest()
        print(
            md5(data).hexdigest(),
            sha1(data).hexdigest(),
            sha256(data).hexdigest(),
            sha512(data).hexdigest(),
            hmac_sha256(key, data).hexdigest(),
            crc32(data),
        )
    print((file_sha256(SAMPLE) or stop).hexdigest())
"""


def test_hashlib_matches_python(folder: Path):
    sizes = [0, 1, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 150_000]
    sample_data = bytes((at * 37 + 13) % 256 for at in range(150_000))
    sample_path = folder / "sample.bin"
    sample_path.write_bytes(sample_data)

    wanted = []
    for size in sizes:
        data = bytes((at * 37 + 13) % 256 for at in range(size))
        key = bytes((at * 37 + 13) % 256 for at in range(size % 80))
        wanted.append(
            " ".join(
                [
                    hashlib.md5(data).hexdigest(),
                    hashlib.sha1(data).hexdigest(),
                    hashlib.sha256(data).hexdigest(),
                    hashlib.sha512(data).hexdigest(),
                    hmac.new(key, data, hashlib.sha256).hexdigest(),
                    str(zlib.crc32(data)),
                ]
            )
        )
    wanted.append(hashlib.sha256(sample_data).hexdigest())
    assert lines(folder, HASHLIB, sizes=sizes, sample=str(sample_path)) == wanted


UUID = """
from std.uuid import (
    UuidError,
    namespace_dns,
    namespace_oid,
    namespace_url,
    namespace_x500,
    parse_uuid,
    uuid5,
)


def main():
    namespaces = [namespace_dns(), namespace_url(), namespace_oid(), namespace_x500()]
    for ns in namespaces:
        for name in NAMES:
            u = uuid5(ns, name)
            print(str(u), u.hex(), u.version())
    for text in TEXTS:
        try:
            u = parse_uuid(text)
            print(str(u), u.version())
        except UuidError:
            print("wrong")
"""


def test_uuid_matches_python(folder: Path):
    names = ["", "python.org", "https://example.com/a?b=1", "café", "a" * 200]
    texts = [
        "550e8400-e29b-41d4-a716-446655440000",
        "550E8400-E29B-41D4-A716-446655440000",
        "550e8400e29b41d4a716446655440000",
        "{550e8400-e29b-41d4-a716-446655440000}",
        "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
        "00000000-0000-0000-0000-000000000000",
        "not-a-uuid",
        "550e8400-e29b-41d4-a716-44665544000g",
    ]
    namespaces = [uuid.NAMESPACE_DNS, uuid.NAMESPACE_URL, uuid.NAMESPACE_OID, uuid.NAMESPACE_X500]

    wanted = []
    for ns in namespaces:
        for name in names:
            u = uuid.uuid5(ns, name)
            wanted.append(f"{u} {u.hex} {u.version}")
    for text in texts:
        try:
            u = uuid.UUID(text)
            wanted.append(f"{u} {u.version}")
        except ValueError:
            wanted.append("wrong")
    assert lines(folder, UUID, names=names, texts=texts) == wanted


SECRETS = """
from std.secrets import compare_digest, token_bytes, token_hex, token_urlsafe


def main():
    for size in SIZES:
        print(
            len(token_bytes(size) or stop),
            len(token_hex(size) or stop),
            len(token_urlsafe(size) or stop),
        )
    for left, right in PAIRS:
        print(compare_digest(left, right))
"""


def test_secrets_matches_python(folder: Path):
    sizes = [0, 1, 2, 3, 4, 15, 16, 32, 64]
    pairs = [
        (b"", b""),
        (b"abc", b"abc"),
        (b"abc", b"abd"),
        (b"abc", b"ab"),
        (b"\x00\xff", b"\x00\xff"),
        (b"\x00\xff", b"\x00\xfe"),
    ]
    wanted = [
        f"{len(secrets.token_bytes(s))} {len(secrets.token_hex(s))} {len(secrets.token_urlsafe(s))}"
        for s in sizes
    ]
    wanted += [str(secrets.compare_digest(left, right)) for left, right in pairs]
    assert lines(folder, SECRETS, sizes=sizes, pairs=pairs) == wanted


PATHS = """
from std.path import extension, is_absolute, join, join_all, name, normalize, parent, parts
from std.path import relative_to, separator, stem


def main():
    print(separator())
    for path in PATHS:
        print(
            parent(path),
            name(path),
            stem(path),
            extension(path),
            normalize(path),
            parts(path),
            is_absolute(path),
        )
    for path, base in RELATIVE:
        print(relative_to(path, base))
    for one, two in JOINS:
        print(join(one, two))
    for group in JOIN_ALL:
        print(join_all(group))
"""


def test_path_matches_posixpath_and_pinned_drive_rules(folder: Path):
    paths = [
        "",
        ".",
        "..",
        "a",
        "a/..",
        "a/",
        "a/b",
        "/",
        "/a//b/",
        ".bashrc",
        ".tar.gz",
        "..file",
        "...",
        "file.",
        "archive.tar.gz",
        "C:",
        "C:file",
        "foo:",
    ]
    relative = [
        ("a/b/c", "a"),
        ("a/./b", "a/b"),
        ("a/../b", "."),
        ("a/b", "a/c"),
        ("/a/b", "/"),
        ("..", "."),
        ("C:a", "D:"),
    ]
    joins = [
        ("a", "b"),
        ("a", "/b"),
        ("a", ""),
        ("", "b"),
        ("foo:", "bar"),
        ("a/foo:", "bar"),
        ("1:", "a"),
        ("C:/a", "C:b"),
        ("C:/a", "/b"),
        ("C:a", "C:b"),
        ("C:a", "D:b"),
        ("C:", "b"),
        ("C:/", "C:"),
        ("C:/a/", "C:"),
    ]
    join_all_cases = [
        ["a", "b", "c"],
        ["C:/a", "C:b", "c"],
        ["C:", "a", "b"],
        ["a", "/b", "c"],
        [],
    ]

    wanted = [os.sep]
    for path in paths:
        pure = PurePosixPath(path)
        file_stem = pure.stem
        file_suffix = pure.suffix
        if path == "..file":
            file_stem, file_suffix = "..file", ""
        if path == "file.":
            file_stem, file_suffix = "file.", ""
        if path == "C:":
            wanted.append("C:    C: ['C:'] False")
        elif path == "C:file":
            wanted.append("C: file file  C:file ['C:', 'file'] False")
        else:
            wanted.append(
                f"{pure.parent} {pure.name} {file_stem} {file_suffix} {posixpath.normpath(path)} "
                f"{list(pure.parts)} {pure.is_absolute()}"
            )
    wanted.extend(["b/c", ".", "b", None, "a/b", None, None])
    wanted.extend(posixpath.join(one, two) for one, two in joins[:4])
    wanted.extend(
        [
            "foo:/bar",
            "a/foo:/bar",
            "1:/a",
            "C:/a/b",
            "C:/b",
            "C:a/b",
            "D:b",
            "C:b",
            "C:/",
            "C:/a/",
        ]
    )
    wanted.extend(["a/b/c", "C:/a/b/c", "C:a/b", "/b/c", ""])
    wanted = [str(value) if value is not None else "None" for value in wanted]
    assert (
        lines(
            folder,
            PATHS,
            paths=paths,
            relative=relative,
            joins=joins,
            join_all=join_all_cases,
        )
        == wanted
    )
