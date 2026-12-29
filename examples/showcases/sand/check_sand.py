"""Check motion, reactions and the RGB buffer without a window."""

import os

import carnelian

os.environ["CARGO_NET_OFFLINE"] = "true"
carnelian.allow_imports()
from sand import Material, SandWorld  # noqa: E402


def main() -> None:
    """Drop a grain, pour water and test two reactions."""
    world = SandWorld(20, 20)
    world.paint(10, 0, 0, Material.Sand)
    for row in range(1, 20):
        world.step()
        assert world.at(10, row) == Material.Sand

    water = SandWorld(30, 20)
    water.paint(15, 10, 5, Material.Water)
    initial = list(water.cells).count(Material.Water)
    for _ in range(600):
        water.step()
    depths = [sum(water.at(x, y) == Material.Water for y in range(20)) for x in range(30)]
    assert sum(depths) == initial and max(depths) - min(depths) <= 1

    reaction = SandWorld(8, 8)
    reaction.set_at(3, 3, Material.Lava)
    reaction.set_at(3, 4, Material.Water)
    reaction.step()
    assert Material.Stone in reaction.cells and Material.Steam in reaction.cells

    acid = SandWorld(12, 12)
    acid.set_at(6, 3, Material.Stone)
    acid.set_at(6, 1, Material.Acid)
    acid.step()
    assert acid.at(6, 2) == Material.Acid
    pixels = acid.image()
    assert len(pixels) == 12 * 12 * 3
    at = (2 * 12 + 6) * 3
    red, green, blue = pixels[at : at + 3]
    assert green > max(red, blue)

    acid.step()
    assert Material.Stone not in acid.cells and Material.Acid not in acid.cells
    print("Sand, water, lava and acid checks passed.")


if __name__ == "__main__":
    main()
