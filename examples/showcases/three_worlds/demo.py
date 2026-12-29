"""Python searches the log that Rust searches, with the same compiled code."""

from pathlib import Path

from three_worlds import QueryError, query, to_json


def main() -> None:
    """Print matches and show the cause of an invalid regular expression."""
    lines = Path(__file__).with_name("logs.txt").read_text(encoding="utf-8").splitlines()
    for wanted in ["tmout", "level=warn", r"service=api regex=[A-Z]\S+$", "regex=("]:
        print(f"query({wanted!r})")
        try:
            results = query(lines, wanted)
        except QueryError as error:
            print(f"Invalid term {error.text!r}: {error.__cause__}")
        else:
            print(to_json(results))


if __name__ == "__main__":
    main()
