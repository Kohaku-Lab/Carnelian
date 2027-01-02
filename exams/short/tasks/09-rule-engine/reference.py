import sys
from dataclasses import dataclass, field
from typing import Callable


def parse_int(text: str) -> int | None:
    s = text[1:] if text and text[0] in "+-" else text
    return int(text) if s and s.isascii() and s.isdigit() else None


@dataclass
class EventResult:
    score: int = 0
    tags: set[str] = field(default_factory=set)
    alerts: list[str] = field(default_factory=list)


Predicate = Callable[[dict[str, str]], bool]
Action = Callable[[EventResult], None]


@dataclass
class Rule:
    name: str
    order: int
    priority: int
    event_type: str
    predicate: Predicate
    action: Action
    enabled: bool = True
    hits: int = 0


def make_predicate(fld: str, op: str, val: str) -> tuple[Predicate | None, str | None]:
    if op in (">", ">=", "<", "<="):
        target = parse_int(val)
        if target is None:
            return None, "invalid integer"
        cmp_ops = {">": lambda a, b: a > b, ">=": lambda a, b: a >= b, "<": lambda a, b: a < b, "<=": lambda a, b: a <= b}
        cmp_fn = cmp_ops[op]

        def num_pred(fields: dict[str, str]) -> bool:
            num = parse_int(fields[fld]) if fld in fields else None
            return num is not None and cmp_fn(num, target)

        return num_pred, None
    str_ops: dict[str, Predicate] = {
        "==": lambda f: fld in f and f[fld] == val,
        "!=": lambda f: fld in f and f[fld] != val,
        "contains": lambda f: fld in f and val in f[fld],
        "prefix": lambda f: fld in f and f[fld].startswith(val),
    }
    return (str_ops[op], None) if op in str_ops else (None, f"invalid operator {op}")


def make_action(rule_name: str, kind: str, arg: str) -> tuple[Action | None, str | None]:
    if kind == "ALERT":
        return (lambda res: res.alerts.append(f"{rule_name}:{arg}")), None
    if kind == "TAG":
        return (lambda res: res.tags.add(arg)), None
    if kind == "SCORE":
        delta = parse_int(arg)
        if delta is None:
            return None, "invalid integer"
        return (lambda res: setattr(res, "score", res.score + delta)), None
    return None, f"invalid action {kind}"


class Engine:
    def __init__(self) -> None:
        self.rules: dict[str, Rule] = {}
        self.next_order = 0

    def handle(self, line_no: int, raw: str) -> list[str]:
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            return []
        toks = stripped.split()
        cmd = toks[0]
        err_pfx = f"ERROR line {line_no}: "
        if cmd not in ("RULE", "DISABLE", "ENABLE", "REMOVE", "EVENT", "STATS"):
            return [f"{err_pfx}unknown command {cmd}"]
        if cmd == "STATS":
            if len(toks) != 1:
                return [f"{err_pfx}invalid syntax"]
            if not self.rules:
                return ["STATS NONE"]
            return [
                f"RULE {r.name} enabled={'true' if r.enabled else 'false'} hits={r.hits}"
                for r in sorted(self.rules.values(), key=lambda r: r.order)
            ]
        if cmd in ("DISABLE", "ENABLE", "REMOVE"):
            if len(toks) != 2:
                return [f"{err_pfx}invalid syntax"]
            if toks[1] not in self.rules:
                return [f"{err_pfx}unknown rule {toks[1]}"]
            if cmd == "REMOVE":
                del self.rules[toks[1]]
            else:
                self.rules[toks[1]].enabled = cmd == "ENABLE"
            return []
        if cmd == "RULE":
            if len(toks) != 11 or toks[4] != "WHEN" or toks[8] != "THEN":
                return [f"{err_pfx}invalid syntax"]
            name, prio_s, etype = toks[1], toks[2], toks[3]
            if name in self.rules:
                return [f"{err_pfx}duplicate rule {name}"]
            prio = parse_int(prio_s)
            if prio is None:
                return [f"{err_pfx}invalid integer"]
            pred, err = make_predicate(toks[5], toks[6], toks[7])
            if err:
                return [f"{err_pfx}{err}"]
            act, err = make_action(name, toks[9], toks[10])
            if err:
                return [f"{err_pfx}{err}"]
            assert pred is not None and act is not None
            self.rules[name] = Rule(name, self.next_order, prio, etype, pred, act)
            self.next_order += 1
            return []
        if len(toks) < 3:
            return [f"{err_pfx}invalid syntax"]
        fields: dict[str, str] = {}
        for tok in toks[3:]:
            if "=" not in tok or tok.startswith("="):
                return [f"{err_pfx}invalid field {tok}"]
            k, v = tok.split("=", 1)
            fields[k] = v
        candidates = sorted(
            (r for r in self.rules.values() if r.enabled and r.event_type in (toks[2], "*")),
            key=lambda r: (r.priority, r.order),
        )
        res = EventResult()
        for rule in candidates:
            if rule.predicate(fields):
                rule.hits += 1
                rule.action(res)
        return [
            f"EVENT {toks[1]} score={res.score} "
            f"tags=[{','.join(sorted(res.tags))}] alerts=[{','.join(res.alerts)}]"
        ]


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    engine = Engine()
    for line_no, raw in enumerate(sys.stdin.read().splitlines(), start=1):
        for out in engine.handle(line_no, raw):
            print(out)


if __name__ == "__main__":
    main()
