"""The ``carnelian`` command; ``src/carnelian-rust/cli`` does the work."""

import sys

from carnelian._rs import run


def main() -> int:
    return run(sys.argv[1:])


if __name__ == "__main__":
    sys.exit(main())
