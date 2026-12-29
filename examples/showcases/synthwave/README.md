# Carnelian Night Synthwave

A modular chiptune synthesizer without external dependencies, written entirely in Carnelian. It renders a short track,
prints an ASCII loudness picture, and writes a mono 16-bit PCM WAVE file.

- `wave.crn` defines composable oscillators and uses `std.math` trigonometry and powers, plus seeded `std.random` noise.
- `sequencer.crn` contains bass, arpeggio, pad and drum patterns with exponential envelopes from `std.math`.
- `effects.crn` contains the low-pass, delay, warm `tanh` soft clip, and fade effects.
- `wav.crn` encodes RIFF/WAVE bytes and uses `std.math.clamp` and `round_to` for PCM conversion.
- `main.crn` provides `--output`/`-o`, `--bpm`/`-b`, built-in `--help`, timing with `std.time.Instant`, and an RMS summary.

```console
cd examples/showcases/synthwave
carnelian check main.crn
carnelian format --check main.crn wave.crn sequencer.crn effects.crn wav.crn
carnelian run main.crn --output carnelian_night.wav --bpm 120
ffplay carnelian_night.wav
```

The default output is `carnelian_night.wav` in the current folder. The track is seven seconds, mono, 44.1 kHz and 16-bit.
The seeded noise generator makes repeated runs deterministic. When a file cannot be written, the program reports the I/O error.
