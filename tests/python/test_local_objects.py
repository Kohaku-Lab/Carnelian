"""Threads in one Python interpreter can share exported objects."""

import copy
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

PLAYERS = """
export Player, Team, best, lookup, heal, first_hp to python
export Pick, Ticket, Kind, Choice, score, opaque, explicit to python
export add to python(release_gil=True)


class Player:
    name: str
    hp: int

    def hit(mutable self, n: int):
        self.hp -= n

    def __hash__(self) -> int:
        return hash(self.name)


class Team:
    lead: Player


enum Pick:
    Nobody
    One(p: Player)


enum Ticket:
    Picked(item: Pick)


enum Kind:
    Normal
    Special


class Choice:
    choice: Pick


def opaque() -> int:
    rust:
        let p = PlayerRef::new(String::new(), 2);
        let _other = p.clone();
        2


def score() -> int:
    return opaque()


def explicit() -> int:
    return opaque()


def first_hp(players: view list[own Player]) -> int:
    rust:
        players[0].hp


def best(players: list[Player]) -> Player:
    return players[0]


def lookup(players: dict[str, Player]) -> Player:
    return players["ann"]


def heal(mutable player: Player):
    player.hp += 1


def add(n: int) -> int:
    return n + 1
"""

HANDWRITTEN = """
pub mod python {
    use pyo3::prelude::*;
    use crate::made::{Player, PlayerRef};

    pub fn add_to(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_function(wrap_pyfunction!(copied_hit, module)?)?;
        module.add_function(wrap_pyfunction!(first_hit, module)?)
    }

    #[pyfunction]
    fn copied_hit(mut players: Vec<Player>) -> i64 {
        players[0].hp -= 1;
        players[0].hp
    }

    #[pyfunction]
    fn first_hit(players: Vec<PlayerRef>) {
        players[0].hit(1);
    }
}
"""


@pytest.fixture(scope="module")
def players(tmp_path_factory: pytest.TempPathFactory) -> ModuleType:
    """Build the extension and verify that object access keeps the interpreter lock."""
    path = tmp_path_factory.mktemp("players") / "main.crn"
    path.write_text(PLAYERS, encoding="utf-8")
    rust = to_rust(path)
    for name in ("opaque", "score", "explicit"):
        body = rust.split(f"fn call_{name}(")[1].split("\n    }")[0]
        assert ".detach(" not in body
    return build_extension("players", rust, handwritten=HANDWRITTEN)


def test_handles_in_fields_and_containers(players: ModuleType):
    ann = players.Player("Ann", 20)
    team = players.Team(ann)
    team.lead.hp -= 5
    assert players.first_hp([ann]) == ann.hp == 15
    players.best([ann]).hit(3)
    assert ann.hp == 12
    players.heal(players.lookup({"ann": ann}))
    assert team.lead == players.Player("Ann", 13)
    copy.copy(ann).hit(1)
    copy.deepcopy(team).lead.hit(2)
    assert ann.hp == 13


def test_handwritten_function_gets_a_copy_on_each_thread(players: ModuleType):
    ann = players.Player("Ann", 10)
    assert players.copied_hit([ann]) == 9
    assert ann.hp == 10
    with ThreadPoolExecutor(max_workers=1) as pool:
        assert pool.submit(players.copied_hit, [ann]).result() == 9
    assert ann.hp == 10


def test_handwritten_function_extracts_the_same_handle(players: ModuleType):
    ann = players.Player("Ann", 10)
    players.first_hit([ann])
    assert ann.hp == 9
    with ThreadPoolExecutor(max_workers=1) as pool:
        pool.submit(players.first_hit, [ann]).result()
    assert ann.hp == 8


def test_changes_on_another_thread_reach_the_original(players: ModuleType):
    ann = players.Player("Ann", 20)

    def update():
        assert ann.hp == 20
        ann.hp = 4
        ann.hit(1)
        players.heal(ann)
        assert players.first_hp([ann]) == 4
        players.best([ann]).hit(1)
        players.lookup({"ann": ann}).hit(1)
        assert ann == players.Player("Ann", 2)
        copied = copy.deepcopy(ann)
        copied.hit(1)
        assert copied.hp == 1
        return players.Team(ann), copy.copy(ann), repr(ann), hash(ann)

    with ThreadPoolExecutor(max_workers=1) as pool:
        team, copied, text, number = pool.submit(update).result()
        assert pool.submit(players.add, 41).result() == 42
        assert pool.submit(lambda: players.Player("Bob", 30).hp).result() == 30
    assert ann.hp == 2 and text == repr(ann) and number == hash(ann)
    team.lead.hit(1)
    assert ann.hp == 1 and copied.hp == 2


def test_variants_and_their_fields_work_on_each_thread(players: ModuleType):
    ann = players.Player("Ann", 4)
    pick = players.Pick.One(ann)
    ticket = players.Ticket.Picked(pick)
    players.Choice(pick).choice.p.hit(1)
    assert ticket.item.p == ann and ann.hp == 3
    assert players.explicit() == players.score() == 2
    with ThreadPoolExecutor(max_workers=1) as pool:
        assert pool.submit(repr, players.Kind.Normal).result() == "Kind.Normal"
        assert pool.submit(repr, players.Pick.Nobody).result() == "Pick.Nobody"
        assert pool.submit(copy.copy, players.Pick.Nobody).result() == players.Pick.Nobody
        assert pool.submit(repr, pick).result() == repr(pick)
        assert pool.submit(lambda: ticket.item == pick).result()
        assert pool.submit(copy.copy, pick).result() == pick
        pool.submit(lambda: players.Choice(pick).choice.p.hit(1)).result()
    assert ann.hp == ticket.item.p.hp == 2


def test_last_reference_can_be_released_elsewhere(players: ModuleType):
    only = [players.Player("Ann", 20)]
    with ThreadPoolExecutor(max_workers=1) as pool:
        pool.submit(only.clear).result()
        assert not only
        assert pool.submit(players.add, 9).result() == 10


def test_release_is_refused_through_a_helper(tmp_path: Path):
    path = tmp_path / "main.crn"
    path.write_text(
        PLAYERS.replace("export add", "export add, hidden") + "\n\n"
        "def helper() -> int:\n    return Player('Ann', 1).hp\n\n\n"
        "def hidden() -> int:\n    return helper()\n",
        encoding="utf-8",
    )
    checked = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", path],
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert checked.returncode != 0
    assert "`hidden` uses a shared object" in checked.stderr
    assert "omit `release_gil=True`" in checked.stderr
