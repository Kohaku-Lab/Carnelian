"""Paint materials into a falling-sand simulation."""

import os

import pygame

import carnelian

os.environ["CARGO_NET_OFFLINE"] = "true"
carnelian.allow_imports()
from sand import Material, SandWorld  # noqa: E402

WIDTH, HEIGHT, SCALE = 240, 160, 4
PALETTE = {
    Material.Sand: (237, 184, 67),
    Material.Water: (48, 164, 255),
    Material.Lava: (255, 77, 25),
    Material.Fire: (255, 215, 45),
    Material.Wood: (139, 78, 42),
    Material.Stone: (112, 124, 145),
    Material.Acid: (104, 255, 106),
}
KEYS = {pygame.K_1 + i: kind for i, kind in enumerate(PALETTE)}


def paint_segment(
    world: SandWorld, start: tuple[int, int], end: tuple[int, int], radius: int, kind: Material
) -> None:
    """Paint every grid point between two mouse samples."""
    x, y = start
    dx, dy = end[0] - x, end[1] - y
    distance = max(abs(dx), abs(dy), 1)
    for index in range(distance + 1):
        fraction = index / distance
        world.paint(round(x + dx * fraction), round(y + dy * fraction), radius, kind)


def run() -> None:
    """Handle the brush and display the RGB image from Carnelian."""
    pygame.init()
    screen = pygame.display.set_mode((WIDTH * SCALE, HEIGHT * SCALE))
    pygame.display.set_caption("Carnelian · Falling Sand")
    world = SandWorld(WIDTH, HEIGHT)
    selected = Material.Sand
    radius = 4
    eraser = paused = False
    clock = pygame.time.Clock()
    font = pygame.font.Font(None, 22)
    previous = None
    buttons = {kind: pygame.Rect(8 + i * 48, 34, 44, 24) for i, kind in enumerate(PALETTE)}

    while True:
        for event in pygame.event.get():
            if event.type == pygame.QUIT:
                return
            if event.type == pygame.KEYDOWN:
                if event.key in KEYS:
                    selected = KEYS[event.key]
                    eraser = False
                elif event.key == pygame.K_e:
                    eraser = not eraser
                elif event.key == pygame.K_c:
                    world = SandWorld(WIDTH, HEIGHT)
                elif event.key == pygame.K_SPACE:
                    paused = not paused
                elif event.key == pygame.K_ESCAPE:
                    return
            elif event.type == pygame.MOUSEWHEEL:
                radius = max(1, min(18, radius + event.y))
            elif event.type == pygame.MOUSEBUTTONDOWN and event.button == 1:
                previous = None
                for kind, rect in buttons.items():
                    if rect.collidepoint(event.pos):
                        selected = kind
                        eraser = False

        position = pygame.mouse.get_pos()
        brush = Material.Empty if eraser else selected
        if pygame.mouse.get_pressed()[0] and not any(
            r.collidepoint(position) for r in buttons.values()
        ):
            current = (position[0] // SCALE, position[1] // SCALE)
            paint_segment(world, previous or current, current, radius, brush)
            previous = current
        else:
            previous = None

        if not paused:
            world.step()
        image = pygame.image.frombuffer(world.image(), (WIDTH, HEIGHT), "RGB")
        screen.blit(pygame.transform.scale(image, screen.get_size()), (0, 0))

        for number, (kind, rect) in enumerate(buttons.items(), 1):
            pygame.draw.rect(screen, PALETTE[kind], rect)
            if kind == brush:
                pygame.draw.rect(screen, "white", rect, 3)
            screen.blit(font.render(str(number), True, "black"), (rect.x + 17, rect.y + 4))
        pygame.draw.circle(screen, "white", position, radius * SCALE, 2)
        status = "PAUSED" if paused else f"{clock.get_fps():.1f} FPS"
        label = f"{'ERASER' if eraser else selected}  brush {radius}  {status}"
        screen.blit(font.render(label, True, "white"), (12, 10))
        pygame.display.flip()
        clock.tick(60)


if __name__ == "__main__":
    try:
        run()
    finally:
        pygame.quit()
