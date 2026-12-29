"""Messages for the log."""

import io
import logging
import re
from pathlib import Path

import pytest
from programs import TESTS, run

TIMESTAMP = r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3}Z "


def test_levels_match_python_logging(folder: Path):
    output = io.StringIO()
    handler = logging.StreamHandler(output)
    handler.setFormatter(logging.Formatter("%(levelname)s %(name)s: %(message)s"))
    levels = [logging.DEBUG, logging.INFO, logging.WARNING, logging.ERROR, 100]
    for threshold in [logging.WARNING, *levels]:
        root = logging.Logger("root", level=threshold)
        shop = logging.Logger("shop")
        stock = logging.Logger("shop.stock")
        shop.parent = stock.parent = root
        root.addHandler(handler)
        root.debug("checking")
        shop.info("started")
        root.warning("sold out")
        stock.error("missing Ω")

    code, said, why = run(TESTS / "test_logging.crn")
    assert code == 0 and not said, why
    assert all(re.match(TIMESTAMP, line) for line in why.splitlines())
    assert re.sub(TIMESTAMP, "", why, flags=re.MULTILINE) == output.getvalue()


def test_log_writes_levels_timestamps_and_global_fallback(folder: Path):
    """Checks helpers, timestamps, and a logger that falls back to the global level."""
    program = folder / "log_output.crn"
    program.write_text(
        r"""
from std.logging import DEBUG, ERROR, WARNING, Logger, debug, error, info, log, set_level, warning


def main():
    debug("hidden default debug")
    info("hidden default info")
    set_level(WARNING)
    warning("ready", fields={"note": "two words"})
    error("broken")
    log(ERROR, "via log")
    logger = Logger("api", DEBUG, {"service": "web"})
    logger.debug("debug")
    logger.info("info", {"service": "app", "status": "OK"})
    logger.set_level(None)
    logger.warning("visible warning fallback")
    set_level(ERROR)
    logger.warning("hidden warning fallback")
    logger.error("visible error fallback")
    logger.log(ERROR, "via logger")
    error("C:\\temp\nforged\r\x1b\x00\u0085\u2028\u2029", "a\\b\n", {"k\n": 'a\\b"\t'})
""".lstrip(),
        encoding="utf-8",
    )
    code, said, why = run(program)
    assert code == 0 and said == "", why
    assert "hidden" not in why
    lines = why.splitlines()
    assert all(re.match(TIMESTAMP, line) for line in lines)
    assert [re.sub(TIMESTAMP, "", line) for line in lines] == [
        'WARNING root: ready note="two words"',
        "ERROR root: broken",
        "ERROR root: via log",
        "DEBUG api: debug service=web",
        "INFO api: info service=app status=OK",
        "WARNING api: visible warning fallback service=web",
        "ERROR api: visible error fallback service=web",
        "ERROR api: via logger service=web",
        r'ERROR a\b\n: C:\temp\nforged\r\x1B\x00\x85\u2028\u2029 "k\n"="a\\b\"\t"',
    ]


@pytest.mark.parametrize(
    "call", ["set_level(12)", "Logger(level=17)", 'log(OFF, "off")', "named.set_level(12)"]
)
def test_invalid_log_levels_stop_at_the_call(folder: Path, call: str):
    """Rejects an unknown threshold or a threshold used as a severity."""
    program = folder / "bad_log.crn"
    source = f"""from std.logging import OFF, Logger, log, set_level


def main():
    named = Logger()
    {call}
"""
    program.write_text(source, encoding="utf-8")
    code, _, why = run(program)
    assert code != 0 and "expected DEBUG" in why and "panicked" not in why, why
