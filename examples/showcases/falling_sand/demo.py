"""Terminal and benchmark demos for the falling-sand extension."""

import argparse
import sys
import time

from falling_sand import BoundsError, Cell, World

# What a terminal is told before and after the animation.
BEGIN = "\x1b[?25l\x1b[2J"
END = "\x1b[?25h\x1b[0m\n"


def make_scene(width: int, height: int) -> World:
    """Create a colorful deterministic scene with every material."""
    world = World(width, height)
    world.paint(width // 2, 8, 6, Cell.Sand)
    world.paint(width // 4, 10, 5, Cell.Water)
    world.paint(width // 4, height - 5, 2, Cell.Stone)

    world.paint(width * 3 // 4, height - 7, 2, Cell.Wood)
    world.paint(width * 3 // 4, height - 10, 2, Cell.Fire)
    world.paint(width - 10, 8, 4, Cell.Acid)
    world.paint(width - 10, height - 7, 5, Cell.Stone)
    return world


def kind_of(cell: Cell) -> str:
    """Say how a material behaves, with the `match` of Python on the native class."""
    match cell:
        case Cell.Sand:
            return "powder"
        case Cell.Water | Cell.Acid:
            return "liquid"
        case Cell.Stone | Cell.Wood:
            return "solid"
        case Cell.Fire | Cell.Steam:
            return "hot"
        case _:
            return "nothing"


def verify_python_features(world: World) -> None:
    """Exercise enum matching, the custom exception, and frame conversion."""
    kinds = {kind_of(cell) for cell in world.grid}
    if kinds != {"powder", "liquid", "solid", "hot", "nothing"}:
        raise RuntimeError(f"Python match found only {sorted(kinds)}")
    if len(world.render_rgba()) != world.width * world.height * 4:
        raise RuntimeError("the native frame has the wrong size")

    try:
        world.paint(-1, 0, 1, Cell.Sand)
    except BoundsError as error:
        print(f"BoundsError: {error}")
    else:
        raise RuntimeError("BoundsError was not raised")


def animate(world: World, frames: int) -> None:
    """Draw the world in the terminal while it changes."""
    sys.stdout.write(BEGIN)
    try:
        for _ in range(frames):
            sys.stdout.write(world.render_ansi())
            sys.stdout.flush()
            world.step()
            time.sleep(1 / 30)
    except KeyboardInterrupt:
        pass
    finally:
        sys.stdout.write(END)


def measure(world: World, ticks: int) -> None:
    """Run the world without drawing, and print how fast it is."""
    elapsed = world.benchmark(ticks)

    cells = world.width * world.height
    print(f"steps={world.steps} cells={cells} steps/sec={ticks / elapsed:.1f}")


def main() -> None:
    """Parse the options and run one of the demos."""
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--headless", action="store_true", help="run without drawing")
    modes.add_argument("--bench", action="store_true", help="benchmark a larger world")
    options = parser.parse_args()

    world = make_scene(160, 96) if options.bench else make_scene(72, 36)
    verify_python_features(world)
    if options.bench:
        measure(world, 2000)
    elif options.headless:
        measure(world, 240)
    else:
        animate(world, 240)
    print(world.counts())


if __name__ == "__main__":
    main()
