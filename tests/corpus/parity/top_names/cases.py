"""Users with few different scores, so that many of them are equal."""

from random import Random
from types import SimpleNamespace

SCORES = ["-0.0", "0.0", "1.5", "-2.25", "1e300", "inf"]


def line(random: Random) -> str:
    """A limit, and users as `name,score,active`."""
    limit = random.choice([random.randint(-70, 70), 2**63 - 1, -(2**63)])
    count = random.randint(0, random.choice([5, 60]))
    users = [f"u{at},{random.choice(SCORES)},{random.randint(0, 1)}" for at in range(count)]
    return " ".join([str(limit), *users])


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    limit, *users = line.split()
    fields = [user.split(",") for user in users]
    users = [program.User(name, float(score), active == "1") for name, score, active in fields]
    return " ".join(program.top_names(users, int(limit)))
