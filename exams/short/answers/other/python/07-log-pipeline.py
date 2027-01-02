import re
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from itertools import groupby
from string import ascii_lowercase, ascii_uppercase


type Stage = Callable[[list[str]], list[str]]
LOWER: dict[int, int] = str.maketrans(ascii_uppercase, ascii_lowercase)


class ConfigError(Exception):
    pass


@dataclass(slots=True)
class Pipeline:
    stages: list[Stage] = field(default_factory=list)

    def __call__(self, lines: list[str]) -> list[str]:
        for stage in self.stages:
            if not lines:
                break
            lines = stage(lines)
        return lines


def parse_stage(spec: str) -> Stage:
    if not spec:
        raise ConfigError("invalid stage")
    kind, separator, rest = spec.partition(" ")
    if not separator or not rest.strip(" \t"):
        kind = kind.rstrip("\t")
    match kind:
        case "trim" | "lower" | "dedup":
            if not rest.strip(" \t"):
                if kind == "trim":
                    return lambda lines: [line.strip(" \t") for line in lines]
                if kind == "lower":
                    return lambda lines: [line.translate(LOWER) for line in lines]
                return lambda lines: [line for line, _ in groupby(lines)]
        case "keep" | "drop" | "prefix":
            if rest:
                if kind == "keep":
                    return lambda lines: [line for line in lines if rest in line]
                if kind == "drop":
                    return lambda lines: [line for line in lines if rest not in line]
                return lambda lines: [rest + line for line in lines]
        case "replace":
            old, arrow, new = rest.partition(" => ")
            if old and arrow:
                return lambda lines: [line.replace(old, new) for line in lines]
        case "number":
            raw = rest.strip(" \t")
            if re.fullmatch(r"[+-]?[0-9]+", raw):
                start = int(raw)
                return lambda lines: [f"{n}: {line}" for n, line in enumerate(lines, start)]
        case _:
            raise ConfigError(f"unknown stage {kind}")
    raise ConfigError(f"invalid arguments for {kind}")


@dataclass(slots=True)
class Configuration:
    main: Pipeline = field(default_factory=Pipeline)
    named: dict[str, Pipeline] = field(default_factory=dict)
    defining: str | None = None
    block: Pipeline = field(default_factory=Pipeline)

    def process(self, line: str) -> None:
        line = line.lstrip()
        if not line or line.startswith("#"):
            return
        word, *args = line.split()
        current = self.block if self.defining is not None else self.main
        match word:
            case "DEFINE":
                if self.defining is not None:
                    raise ConfigError("nested DEFINE not allowed")
                if len(args) != 1:
                    raise ConfigError("invalid DEFINE")
                if args[0] in self.named:
                    raise ConfigError(f"duplicate pipeline {args[0]}")
                self.defining = args[0]
                self.block = Pipeline()
            case "END":
                if self.defining is None or args:
                    raise ConfigError("unexpected END")
                self.named[self.defining] = self.block
                self.defining = None
            case "USE":
                if len(args) != 1:
                    raise ConfigError("invalid USE")
                if args[0] not in self.named:
                    raise ConfigError(f"unknown pipeline {args[0]}")
                current.stages.append(self.named[args[0]])
            case "STAGE":
                spec = line[len(word) :].lstrip(" \t")
                current.stages.append(parse_stage(spec))
            case _:
                raise ConfigError(f"unknown directive {word}")


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    lines = [line.removesuffix("\n") for line in sys.stdin]
    try:
        divider = lines.index("---")
    except ValueError:
        print("ERROR: missing separator ---")
        return
    config = Configuration()
    for number, line in enumerate(lines[:divider], 1):
        try:
            config.process(line)
        except ConfigError as error:
            print(f"ERROR line {number}: {error}")
            return
    if config.defining is not None:
        print(f"ERROR: unclosed DEFINE {config.defining}")
        return
    result = config.main(lines[divider + 1 :])
    print("\n".join(result) if result else "(empty)")


if __name__ == "__main__":
    main()
