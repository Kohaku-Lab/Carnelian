"""Checks the galaxy, that both ways agree, and what the window shows.

SDL_VIDEODRIVER=dummy python examples/showcases/galaxy/check_galaxy.py
"""

import math
import statistics

import pygame
import showcase
import worker

SECOND = 60


def check_shape(module: object) -> None:
    """The galaxy is in the picture, has two arms, and still has them after 20 seconds."""
    world = module.Galaxy(worker.WIDTH, worker.HEIGHT, worker.STARS)
    begin = [(one.x, one.y) for one in world.stars]
    assert len(set(begin)) == worker.STARS, "two stars begin at the same place"
    for seconds in (0, 20):
        places = [(one.x, one.y) for one in world.stars]
        inside = sum(abs(x) < worker.WIDTH / 2 and abs(y) < worker.HEIGHT / 2 for x, y in places)
        assert inside / worker.STARS > 0.98, f"{inside} stars are left"

        # Around a ring there are twice as many stars in two opposite places than between them.
        ring = [math.atan2(y, x) for x, y in places if 110 < math.hypot(x, y) < 125]
        twofold = math.hypot(sum(map(cos2, ring)), sum(map(sin2, ring))) / len(ring)
        print(f"after {seconds:2} s: {inside / worker.STARS:.1%} in view, arms {twofold:.2f}")
        assert twofold > 0.3, "there are no two arms"
        for _ in range(20 * SECOND if seconds == 0 else 0):
            world.step(False, 0.0, 0.0, 1 / SECOND)

    # The black hole moves the stars near it, and most of all those.
    before = [(one.x, one.y, one.vx, one.vy) for one in world.stars]
    world.step(True, 120.0, 0.0, 1 / SECOND)
    pushed: dict[bool, list[float]] = {True: [], False: []}
    for (x, y, vx, vy), now in zip(before, world.stars, strict=True):
        far = math.hypot(x - 120.0, y)
        if far < 50 or far > 200:
            pushed[far < 50].append(math.hypot(now.vx - vx, now.vy - vy))
    assert statistics.median(pushed[True]) > 2 * statistics.median(pushed[False])


def cos2(angle: float) -> float:
    """The part of a direction that is the same on the opposite side."""
    return math.cos(2 * angle)


def sin2(angle: float) -> float:
    """The other part of it."""
    return math.sin(2 * angle)


def check_same(compiled: object, python: object) -> None:
    """Both ways make the same pictures, also with a black hole."""
    worlds = [one.Galaxy(worker.WIDTH, worker.HEIGHT, 2_000) for one in (compiled, python)]
    for step in range(200):
        pictures = [one.step(step > 80, 100.0 - step, 40.0, 1 / SECOND) for one in worlds]
        assert pictures[0] == pictures[1], f"step {step} differs"
    print("both ways: 200 pictures are the same, byte for byte")


def check_window() -> None:
    """The fast side does not wait, and the black hole is below the pointer on both sides."""
    places = [(showcase.left_of(at) + 90 + at * 200, showcase.TOP + 300) for at in range(2)]
    marks = [(8.0, pygame.event.Event(pygame.QUIT))]
    for at, place in enumerate(places):
        marks.append((3.0 + 2 * at, pygame.event.Event(pygame.MOUSEBUTTONDOWN, pos=place)))
        marks.append((4.9 + 2 * at, pygame.event.Event(pygame.MOUSEBUTTONUP, pos=place)))
    marks.append((7.2, pygame.event.Event(pygame.KEYDOWN, key=pygame.K_s)))
    rates, dark, frames = [], [], []

    def after(now: float, screen: pygame.Surface, sides: list[showcase.Side]) -> None:
        frames.append(now)
        if 2.0 < now < 3.0:
            rates.append([len(side.shown) for side in sides])
        for at in range(2):
            if 4.5 + 2 * at < now < 4.8 + 2 * at:
                x = places[at][0] - showcase.left_of(at)
                spots = [(showcase.left_of(one) + x, places[at][1]) for one in range(2)]
                dark.append(all(sum(screen.get_at(spot)[:3]) == 0 for spot in spots))

    showcase.run(showcase.scripted(marks), after)
    python, compiled = (statistics.median(one) for one in zip(*rates, strict=True))
    print(f"shown per second: Python {python:.0f}, Carnelian {compiled:.0f}")
    print(f"the window itself: {len(frames) / frames[-1]:.0f} per second")
    assert compiled > 3 * python, "the fast side waits for the slow one"
    assert dark and all(dark), "the black hole is not below the pointer"


if __name__ == "__main__":
    fast, slow = worker.as_compiled(), worker.as_python()
    check_shape(fast)
    check_same(fast, slow)
    check_window()
