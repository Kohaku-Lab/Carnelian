"""Structured stderr records from ``std.log``."""

import re

from programs import run


def test_log_writes_levels_timestamps_and_global_fallback(folder):
    """Checks helpers, timestamps, and a logger that falls back to the global level."""
    program = folder / "log_output.crn"
    program.write_text(
        """
from std.log import Level, Logger, debug, error, info, log, set_level, warn


def main():
    debug("hidden default debug")
    info("default info")
    set_level(Level.Warn)
    debug("hidden warn debug")
    info("hidden warn info")
    warn("ready", {"note": "two words"})
    error("broken")
    log(Level.Error, "via log")
    logger = Logger("api", Level.Debug, True, {"service": "web"})
    logger.debug("debug")
    logger.info("info")
    logger.set_level(None)
    logger.warn("visible warn fallback")
    set_level(Level.Error)
    logger.warn("hidden warn fallback")
    logger.error("visible error fallback")
""".lstrip(),
        encoding="utf-8",
    )
    code, said, why = run(program)
    assert code == 0 and said == "", why
    assert "hidden" not in why
    lines = why.splitlines()
    assert lines[:4] == [
        "[INFO] default info",
        '[WARN] ready note="two words"',
        "[ERROR] broken",
        "[ERROR] via log",
    ]
    timestamp = r"^\d+\.\d{3} "
    assert re.match(timestamp + r"\[DEBUG\] \[api\] debug service=web$", lines[4])
    assert re.match(timestamp + r"\[INFO\] \[api\] info service=web$", lines[5])
    assert re.match(
        timestamp + r"\[WARN\] \[api\] visible warn fallback service=web$",
        lines[6],
    )
    assert re.match(
        timestamp + r"\[ERROR\] \[api\] visible error fallback service=web$",
        lines[7],
    )
    assert len(lines) == 8
