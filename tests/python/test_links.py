"""Links and pictures of the documents lead to a file that is there, and to a heading in it."""

import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
OWN = ["README.md", "CONTRIBUTING.md", "SECURITY.md", "CLAUDE.md", "editors/vscode/README.md"]
OWN += ["exams/README.md"]
PAGES = sorted({*(ROOT / name for name in OWN), *ROOT.glob("docs/**/*.md")})
PAGES += sorted(ROOT.glob("examples/**/README.md"))


def prose(page: Path) -> str:
    """The text of a page without its code."""
    text = re.sub(r"^```.*?^```$", "", page.read_text(encoding="utf-8"), flags=re.M | re.S)
    return re.sub(r"`[^`\n]*`", lambda code: re.sub(r"[\[\]()]", "", code[0]), text)


def anchors(page: Path) -> set[str]:
    """The names that GitHub gives to the headings of a page."""
    heads = re.findall(r"^#+ (.*)$", prose(page), re.M)
    return {re.sub(r"[^\w\- ]", "", head.lower()).replace(" ", "-") for head in heads}


@pytest.mark.parametrize("page", PAGES, ids=lambda page: page.relative_to(ROOT).as_posix())
def test_links_lead_somewhere(page: Path):
    wrong = []
    links = re.findall(r"\]\(([^)\s]+)\)", prose(page))
    links += re.findall(r'(?:href|src|srcset)="([^"]+)"', prose(page))
    for link in links:
        path, _, anchor = link.partition("#")
        if "://" in link:
            continue
        target = (page.parent / path).resolve() if path else page
        is_there = target.exists() and ROOT in [target, *target.parents]
        if not is_there or anchor and anchor not in anchors(target):
            wrong.append(link)
    assert not wrong
