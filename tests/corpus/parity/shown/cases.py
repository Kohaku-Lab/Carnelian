"""Texts with quotes and characters that nobody can see, given as numbers."""

from types import SimpleNamespace

SOME = "ab,,'\"\\\n\t\r\0\x7f\x85\xa0\xad\u0301\u200b\u2028\u3000\ufeff\ue000名é{}😀\U000e0001"
# Marks and fillers that Python writes as they are.
SOME += "\u0488\u0903\u115f\u180b\ufe0f\uff9e\U000e0100"


def lines() -> list[str]:
    """Each of the characters alone, and between two others."""
    texts = [
        f"{before}{one}{behind}"
        for one in SOME
        for before in ["", "a", "'"]
        for behind in ["", '"']
    ]
    return [
        f"{' '.join(str(ord(one)) for one in text)};{at % 19 - 9}" for at, text in enumerate(texts)
    ]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    text, number = line.split(";")
    return program.answer("".join(chr(int(one)) for one in text.split()), int(number))
