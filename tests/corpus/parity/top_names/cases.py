"""Users with few different scores, so that many of them are equal."""

from types import SimpleNamespace

SCORES = ["-0.0", "0.0", "1.5", "-2.25", "1e300", "inf"]


def lines() -> list[str]:
    """A limit, and users as `name,score,active`."""
    found = []
    for count in [0, 1, 5, 60]:
        users = [f"u{at},{SCORES[at * 5 % 6]},{int(at % 3 > 0)}" for at in range(count)]
        for limit in [-70, -4, -1, 0, 1, 3, 70, 2**63 - 1, -(2**63)]:
            found.append(" ".join([str(limit), *users]))
    return found


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    limit, *users = line.split()
    fields = [user.split(",") for user in users]
    users = [program.User(name, float(score), active == "1") for name, score, active in fields]
    return " ".join(program.top_names(users, int(limit)))
