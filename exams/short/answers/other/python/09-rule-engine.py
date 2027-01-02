import operator
import re
import sys
from collections.abc import Callable
from dataclasses import dataclass, field


INTEGER: re.Pattern[str] = re.compile(r"[+-]?[0-9]+")
NUMERIC: dict[str, Callable[[int, int], bool]] = {
    ">": operator.gt,
    ">=": operator.ge,
    "<": operator.lt,
    "<=": operator.le,
}


class RuleError(Exception):
    pass


@dataclass(slots=True)
class Result:
    score: int = 0
    tags: set[str] = field(default_factory=set)
    alerts: list[str] = field(default_factory=list)

    def display(self, event_id: str) -> None:
        tags = ",".join(sorted(self.tags))
        alerts = ",".join(self.alerts)
        print(f"EVENT {event_id} score={self.score} tags=[{tags}] alerts=[{alerts}]")


type Predicate = Callable[[str], bool]
type Action = Callable[[Result], None]


@dataclass(slots=True)
class Rule:
    priority: int
    event_type: str
    key: str
    test: Predicate
    act: Action
    enabled: bool = True
    hits: int = 0


def integer(text: str) -> int:
    if not INTEGER.fullmatch(text):
        raise RuleError("invalid integer")
    return int(text)


def predicate(op: str, value: str) -> Predicate:
    if op in NUMERIC:
        compare = NUMERIC[op]
        threshold = integer(value)

        def numeric(actual: str) -> bool:
            return INTEGER.fullmatch(actual) is not None and compare(int(actual), threshold)

        return numeric
    match op:
        case "==":
            return lambda actual: actual == value
        case "!=":
            return lambda actual: actual != value
        case "contains":
            return lambda actual: value in actual
        case "prefix":
            return lambda actual: actual.startswith(value)
        case _:
            raise RuleError(f"invalid operator {op}")


def action(name: str, kind: str, arg: str) -> Action:
    match kind:
        case "ALERT":
            label = f"{name}:{arg}"
            return lambda result: result.alerts.append(label)
        case "TAG":
            return lambda result: result.tags.add(arg)
        case "SCORE":
            delta = integer(arg)

            def score(result: Result) -> None:
                result.score += delta

            return score
        case _:
            raise RuleError(f"invalid action {kind}")


@dataclass(slots=True)
class Engine:
    rules: dict[str, Rule] = field(default_factory=dict)

    def event(self, event_id: str, event_type: str, tokens: list[str]) -> None:
        fields: dict[str, str] = {}
        for token in tokens:
            key, separator, value = token.partition("=")
            if not key or not separator:
                raise RuleError(f"invalid field {token}")
            fields[key] = value

        result = Result()
        candidates = (
            rule for rule in self.rules.values()
            if rule.enabled and rule.event_type in ("*", event_type)
        )
        # Stable sorting keeps dictionary insertion order for equal priorities.
        for rule in sorted(candidates, key=lambda r: r.priority):
            actual = fields.get(rule.key)
            if actual is not None and rule.test(actual):
                rule.hits += 1
                rule.act(result)
        result.display(event_id)

    def execute(self, words: list[str]) -> None:
        match words:
            case ["RULE", name, rank, kind, "WHEN", key, op, value, "THEN", verb, arg]:
                if name in self.rules:
                    raise RuleError(f"duplicate rule {name}")
                priority = integer(rank)
                test = predicate(op, value)
                act = action(name, verb, arg)
                self.rules[name] = Rule(priority, kind, key, test, act)
            case ["DISABLE" | "ENABLE" | "REMOVE", name]:
                if name not in self.rules:
                    raise RuleError(f"unknown rule {name}")
                if words[0] == "REMOVE":
                    del self.rules[name]
                else:
                    self.rules[name].enabled = words[0] == "ENABLE"
            case ["EVENT", event_id, kind, *tokens]:
                self.event(event_id, kind, tokens)
            case ["STATS"]:
                if not self.rules:
                    print("STATS NONE")
                for name, rule in self.rules.items():
                    enabled = "true" if rule.enabled else "false"
                    print(f"RULE {name} enabled={enabled} hits={rule.hits}")
            case ["RULE" | "DISABLE" | "ENABLE" | "REMOVE" | "EVENT" | "STATS", *_]:
                raise RuleError("invalid syntax")
            case _:
                raise RuleError(f"unknown command {words[0]}")


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    engine = Engine()
    for number, line in enumerate(sys.stdin, 1):
        words = re.findall(r"\S+", line, re.ASCII)
        if not words or words[0].startswith("#"):
            continue
        try:
            engine.execute(words)
        except RuleError as error:
            print(f"ERROR line {number}: {error}")


if __name__ == "__main__":
    main()
