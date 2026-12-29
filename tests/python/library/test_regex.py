"""The regular expression module agrees with Python's re for shared syntax."""

import re

from programs import lines

REGEX = r"""
from std.regex import RegexError, find, find_all, is_match, replace, replace_all, split


def main() raises RegexError:
    for pattern, text in CASES:
        print(is_match(pattern, text) or raise)
        found = find(pattern, text) or raise
        if found is None:
            print("None")
        else:
            print(found.text)
            print(found.start)
            print(found.end)
        founds = find_all(pattern, text) or raise
        print([one.text for one in founds])
        print([one.start for one in founds])
        print([one.end for one in founds])
    for pattern, text, replacement, _ in REPLACEMENTS:
        print(replace(pattern, text, replacement) or raise)
        print(replace_all(pattern, text, replacement) or raise)
    for pattern, text in SPLITS:
        print(split(pattern, text) or raise)
"""


def test_regex_is_as_python_re(folder):
    """Compares regular expression matching and character positions with Python."""
    cases = [
        (r"a.b", "a-b"),
        (r"\d+", "é12🙂3"),
        (r"[a-z]+", "éabcZ"),
        (r"^🙂", "🙂abc"),
        (r"(cat|dog)", "cat dog"),
        (r"é", "aé🙂é"),
        (r"missing", "nothing"),
    ]
    replacements = [
        (r"(a)(b)", "ab ab", r"$2$1", r"\g<2>\g<1>"),
        (r"cat", "cat cat", "dog", "dog"),
    ]
    splits = [(r"\s+", "a  b\tc"), (r",", "a,b,,c")]
    wanted = []
    for pattern, text in cases:
        expression = re.compile(pattern)
        wanted.append(str(bool(expression.search(text))))
        found = expression.search(text)
        if found is None:
            wanted.append("None")
        else:
            wanted.extend([found.group(), str(found.start()), str(found.end())])
        founds = list(expression.finditer(text))
        wanted.append(str([one.group() for one in founds]))
        wanted.append(str([one.start() for one in founds]))
        wanted.append(str([one.end() for one in founds]))
    for pattern, text, _, python_replacement in replacements:
        wanted.append(re.sub(pattern, python_replacement, text, count=1))
        wanted.append(re.sub(pattern, python_replacement, text))
    for pattern, text in splits:
        wanted.append(str(re.split(pattern, text)))
    assert lines(folder, REGEX, cases=cases, replacements=replacements, splits=splits) == wanted
