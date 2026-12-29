"""Messages for the log."""

import io
import logging
import re
from pathlib import Path

from programs import TESTS, run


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
    timestamp = r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3}Z "
    assert all(re.match(timestamp, line) for line in why.splitlines())
    assert re.sub(timestamp, "", why, flags=re.MULTILINE) == output.getvalue()

    program = folder / "bad.crn"
    source = "from std.logging import set_level\n\ndef main():\n    set_level(12)\n"
    program.write_text(source, encoding="utf-8")
    code, _, why = run(program)
    assert code != 0 and "expected DEBUG" in why, why
