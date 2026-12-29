"""Python searches the log that Rust searches, with the same compiled code."""

import importlib.util
from pathlib import Path

import native

# An installed package is taken as it is; without one, cargo builds the module now.
if importlib.util.find_spec("three_worlds") is None:
    native.load()

from three_worlds import (
    Level,
    MatchResult,
    QueryError,
    fuzzy_match,
    parse,
    query,
    to_json,
)  # noqa: E402

LOGS = Path(__file__).with_name("logs.txt").read_text(encoding="utf-8").splitlines()


def color(level: Level) -> int:
    """The color of a level, by the `match` of Python on an enum of Carnelian."""
    match level:
        case Level.Debug:
            return 90
        case Level.Info:
            return 36
        case Level.Warn:
            return 33
        case Level.Error:
            return 31
    raise ValueError(level)


def marked(found: MatchResult) -> str:
    """The message with its spans in bold and underlined."""
    text, end = "", 0
    message = found.entry.message
    for start, stop in found.spans:
        text += f"{message[end:start]}\x1b[1;4m{message[start:stop]}\x1b[0m"
        end = stop
    return text + message[end:]


def show(wanted: str) -> None:
    """Prints what a query finds, or why nobody understands it."""
    print(f"query({wanted!r})")
    try:
        results = query(LOGS, wanted)
    except QueryError as error:
        why = str(error.__cause__).splitlines()[-1]
        print(f"  QueryError: {error.text!r}, because of {why!r}")
        return

    for found in results:
        entry = found.entry
        print(f"  \x1b[{color(entry.level)}m{entry.service:<5}\x1b[0m {marked(found)}")
    print(f"  json: {to_json(results)}")


def main() -> None:
    """Shows queries, a query that is wrong, and one function on its own."""
    for wanted in ["tmout", "level=warn", "service=api regex=[A-Z]\\S+$", "regex=("]:
        show(wanted)

    found = fuzzy_match(parse("INFO|shop|green tea"), "gt")
    print(f"fuzzy_match: score {found.score}, spans {found.spans}")


if __name__ == "__main__":
    main()
