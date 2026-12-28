"""The installed package."""

import pytest
from leaderboard import NoPlayers, Player, average, champion, top_names


def test_python_uses_what_is_written_in_carnelian():
    ann, bob = Player("ann", 3), Player("bob", team="blue")
    bob.win(4.5)

    assert top_names([ann, bob]) == ["bob", "ann"]
    assert top_names([ann, bob], limit=1) == ["bob"]
    assert average([ann, bob]) == 3.75
    assert repr(bob) == "Player(name='bob', points=4.5, team='blue')"


def test_an_error_is_an_exception():
    with pytest.raises(NoPlayers, match="nobody plays"):
        average([])


def test_what_is_bound_by_hand_takes_the_same_class():
    assert champion([Player("ann", 1), Player("bob", 2)]) == "bob"
    assert champion([]) is None
