# Maze

Finds the shortest way through a drawn maze. All of it is Carnelian, in three files.

- `search.crn` knows nothing about mazes. `shortest[P: Key]` takes any kind of place, and two functions: one gives the
  places beside another, one guesses how far the goal is. `Queue[T]` holds what waits.
- `maze.crn` reads the drawing. `maze[place]` is the letter at a place, by `__getitem__`. `Walker` is a `trait`: it says
  how hard each ground is, and a `Swimmer` finds its own answer for water.
- `main.crn` puts both together with two `lambda`s. It shows that a slow swimmer rather goes around the pond.

```sh
carnelian run examples/programs/maze/main.crn
```
