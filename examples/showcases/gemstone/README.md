# A spinning gemstone

In this folder, use a truecolor terminal with at least 47 columns and 24 rows:

```sh
carnelian run main.crn
carnelian run main.crn --frames 12
carnelian run main.crn --mode frame
carnelian run main.crn --mode ppm --size 400
```

The first command plays 96 frames. `frame` prints just the first. Each `▀` shows two pixels,
so the terminal image needs an even side length (46 by default). `ppm` instead writes or
replaces `gemstone.ppm` here, a binary P6 image with three bytes per pixel.

Start at `pixel`: each ray advances by the distance to the surface, or stops when it
misses the stone. `Sdf.distance` walks a tree of cuts to find that distance. `shade`
adds reflected light and follows a second ray through the gem. The cuts repeat every
eighth of a turn, so `spin` only needs to draw 32 different frames.
