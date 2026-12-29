# Carnelian falling sand

This showcase keeps a typed cellular world in `sand.crn`. Carnelian owns the simulation, per-grain shades, reactions, and finished RGB pixels. Python hands those RGB bytes directly to `pygame.image.frombuffer`, so Python does not visit the grid one cell at a time.

Each material is a `Material` enum case. The simulation has exhaustive `match` statements. Adding `Acid` asks the compiler to name each `match` that lacks it.

## Run it

From the repository root, create the local environment and install the demo dependencies.

```sh
uv venv .venv
uv pip install --python .venv/bin/python -e ".[dev]"
uv pip install --python .venv/bin/python -r examples/showcases/sand/requirements.txt
```

Run the interactive toy.

```sh
cd examples/showcases/sand
../../../../.venv/bin/python demo.py
```

Controls are number keys 1–7 for sand, water, lava, fire, wood, stone, and acid. The left mouse button paints, the mouse wheel changes brush size, `E` toggles the eraser, `C` clears, and Space pauses. The overlay shows the selected material, brush size, and measured FPS. A click on a color at the top chooses it, too. Strokes interpolate between mouse samples.

The first import uses `carnelian.allow_imports()`. It builds `sand.crn` as a release extension. The compiler's import helper uses Cargo's release profile, so the first import is slower and later frames run against the optimized extension.

## Headless capture

This run pours the scene of the clip without a window, the same way each time:

```sh
cd examples/showcases/sand
SDL_VIDEODRIVER=dummy ../../../../.venv/bin/python demo.py --capture sand.gif
```

It writes `sand.gif`, with every second step, and `sand.png` from the middle of it.

## Adding Acid, step by step

The folder `acid/` holds the whole simulation as it was before acid, with one more line in the enum: `Acid`.
`carnelian check 1_enum_only.crn` names both places that have to decide what acid does:

```text
1_enum_only.crn:142:15: type: there is no case for `Material.Acid`
    |
142 |         match kind:
    |               ^^^^
    = say what happens then:                case Material.Acid:
    = say what happens in every other case: case _:

1_enum_only.crn:227:19: type: there is no case for `Material.Acid`
    |
227 |             match kind:
    |                   ^^^^
    = say what happens then:                case Material.Acid:
    = say what happens in every other case: case _:
```

Two lines say that it flows like a liquid, in `2_it_moves.crn`:

```python
            case Material.Acid:
                self.flow(x, y, kind)
```

Then only the other place is left, which is its color:

```text
2_it_moves.crn:229:19: type: there is no case for `Material.Acid`
    |
229 |             match kind:
    |                   ^^^^
    = say what happens then:                case Material.Acid:
    = say what happens in every other case: case _:
```

```python
                case Material.Acid:
                    red, green, blue = 74, 225, 89
```

`3_it_has_a_color.crn` passes. The compiler knows only of a `match`: what acid does to wood and stone, and its glow,
stand in an `if`, and nothing reminds of those. `sand.crn` has them.

## Checks

```sh
.venv/bin/python examples/showcases/sand/check_sand.py
```

This tests how things fall, flow and react, the messages above, and the window with scripted keys and clicks.
