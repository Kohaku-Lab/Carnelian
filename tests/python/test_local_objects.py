"""Python can keep handles to the objects made on its own thread."""

import copy
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

PLAYERS = """
export Player, Team, best, lookup, heal, first_hp to python
export Pick, Ticket, Kind, Choice, score, opaque to python
export add, explicit to python(release_gil=True)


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

ERROR = "this Player belongs to the thread that made it; make it in this thread, or pass its values"


@pytest.fixture(scope="module")
def players(tmp_path_factory: pytest.TempPathFactory) -> ModuleType:
    """Build the module and check that only a protected handle is stored in each wrapper."""
    path = tmp_path_factory.mktemp("players") / "main.crn"
    path.write_text(PLAYERS, encoding="utf-8")
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("CARNELIAN_STEPS", "1")
        rust = to_rust(path)
    assert "pub(crate) value: super::Kind," in rust
    for name in ("opaque", "score", "explicit"):
        body = rust.split(f"fn call_{name}(")[1].split("\n    }")[0]
        assert (".detach(" in body) == (name == "explicit")
    for name in ("PlayerRef", "TeamRef", "Pick", "Ticket"):
        fields = rust.split(f"pub struct {name} {{")[1].split("}")[0].strip()
        assert fields == f"value: owner::Local<super::{name}>,"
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


def test_handwritten_function_copies_data_only_on_the_creating_thread(players: ModuleType):
    ann = players.Player("Ann", 10)
    assert players.copied_hit([ann]) == 9
    assert ann.hp == 10
    with ThreadPoolExecutor(max_workers=1) as pool, pytest.raises(RuntimeError, match=ERROR):
        pool.submit(players.copied_hit, [ann]).result()
    assert ann.hp == 10


def test_handwritten_function_extracts_the_checked_handle(players: ModuleType):
    ann = players.Player("Ann", 10)
    players.first_hit([ann])
    assert ann.hp == 9
    with ThreadPoolExecutor(max_workers=1) as pool, pytest.raises(RuntimeError, match=ERROR):
        pool.submit(players.first_hit, [ann]).result()
    assert ann.hp == 9


def test_foreign_access_fails_without_changing_the_object(players: ModuleType):
    ann = players.Player("Ann", 20)
    operations = [
        lambda: ann.hp,
        lambda: setattr(ann, "hp", 4),
        lambda: ann.hit(1),
        lambda: players.heal(ann),
        lambda: players.Team(ann),
        lambda: players.first_hp([ann]),
        lambda: players.best([ann]),
        lambda: players.lookup({"ann": ann}),
        lambda: repr(ann),
        lambda: hash(ann),
        lambda: ann == ann,
        lambda: copy.copy(ann),
        lambda: copy.deepcopy(ann),
    ]
    with ThreadPoolExecutor(max_workers=1) as pool:
        for operation in operations:
            with pytest.raises(RuntimeError) as caught:
                pool.submit(operation).result()
            assert str(caught.value) == ERROR
        assert pool.submit(players.add, 41).result() == 42
        assert pool.submit(lambda: players.Player("Bob", 30).hp).result() == 30
    assert ann.hp == 20


def test_variants_keep_their_fields_on_the_creating_thread(players: ModuleType):
    ann = players.Player("Ann", 4)
    pick = players.Pick.One(ann)
    ticket = players.Ticket.Picked(pick)
    players.Choice(pick).choice.p.hit(1)
    assert ticket.item.p == ann and ann.hp == 3
    assert players.explicit() == players.score() == 2
    with ThreadPoolExecutor(max_workers=1) as pool:
        for operation in (
            lambda: pick.p,
            lambda: repr(pick),
            lambda: pick == pick,
            lambda: copy.copy(pick),
            lambda: players.Choice(pick),
            lambda: ticket.item,
        ):
            with pytest.raises(RuntimeError, match="belongs to the thread"):
                pool.submit(operation).result()
        assert pool.submit(repr, players.Kind.Normal).result() == "Kind.Normal"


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
        env={**os.environ, "CARNELIAN_STEPS": "1"},
        check=False,
    )
    assert checked.returncode != 0
    assert "`hidden` uses a shared object" in checked.stderr
    assert "omit `release_gil=True`" in checked.stderr
