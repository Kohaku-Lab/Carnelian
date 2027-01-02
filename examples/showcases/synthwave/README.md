# Carnelian Night

From this folder, render the track at the default 120 beats per minute, or choose
an integer tempo from 30 to 300:

```sh
carnelian run main.crn
carnelian run main.crn --bpm 96
```

Each run writes or replaces `carnelian_night.wav` here (seven seconds of mono,
16-bit PCM at 44,100 Hz). It prints a graph of the peak levels. Open the file
in a WAV player to listen.

[sequencer.crn](sequencer.crn) holds the notes and drum patterns. The `+` in
`pad_pattern` builds a tree of signals; [wave.crn](wave.crn) evaluates that tree
at each sample time. In `main`, try changing the order of the [effects](effects.crn).
Each edits the same list before [wav.crn](wav.crn) packs the samples as bytes.

## Korobeiniki

[korobeiniki.crn](korobeiniki.crn) arranges Korobeiniki (A minor, 24 bars: A–A'–B)
on top of the same synthwave engine, rendered as a seamless 40-second loop at the
default 144 BPM (under one minute across the 100–240 BPM range):

```sh
carnelian run korobeiniki.crn
carnelian run korobeiniki.crn --bpm 160 --out korobeiniki_fast.wav
carnelian run korobeiniki.crn --fade
```

Each run writes `korobeiniki.wav` (mono, 16-bit PCM at 44,100 Hz) with pre-rolled
filter and dotted-eighth delay tails so the loop wraps cleanly without a seam click.

## Bad Apple!! (Full-Length Arrangement)

[bad_apple.crn](bad_apple.crn) and [bad_apple_score.crn](bad_apple_score.crn) build
a full-length (126 bars, 3:39 at 138 BPM) synthwave arrangement of *Bad Apple!!*
on top of the same oscillator, effect, and WAV modules:

```sh
carnelian run --release bad_apple.crn
carnelian run --release bad_apple.crn --bpm 138 --output bad_apple.wav
```
