# Effects in Translop

All audio effects live in the floating **FX window** (toolbar `fx` button,
`F11`, or Sound > Effects window) and the most-used ones also sit in the left
sidebar. Every change **restarts playback** so the effect graph is rebuilt —
with playback stopped, the new value simply applies next time you play.

## Speed (no pitch change)

- Slider 10–200 %, presets ¼/½/¾/1×/1½/2×.
- **Engine (v0.2.0):** when your ffmpeg ships the `rubberband` filter, speed
  and pitch run through **one** rubberband stage
  (`rubberband=tempo=…:pitch=…:transients=crisp`) — a phase-vocoder /
  stretched time-domain hybrid of the same class as the engine inside the
  original Transcribe! program. One stage (instead of atempo stacked on a
  pitch-only rubberband) keeps formants, transients and stereo image cleanly
  intact and stays sample-locked to the selection loop end. Without the
  rubberband filter the app falls back to ffmpeg `atempo` for speed, and the
  pitch control is disabled (atempo is pitch-preserving only).
- Implemented with ffmpeg `atempo` (chained when slower than 0.5×), so the
  pitch stays put while time stretches. At half speed the loop math converts
  ffmpeg's output-time progress back to track time, so loops still turn
  around exactly on the section end.

## Pitch

- **Semitones** ±12 with presets (−1 / 0 / +1 / octave down-up) — uses
  ffmpeg's `rubberband` filter if it is available in the installed build
  (the app probes once at startup; without it the pitch control is disabled
  and playback is unaffected).
- **Cents** ±100 — fine detune, combined with semitones:
  `ratio = 2^((semitones + cents/100) / 12)`.

## Balance

- Left ↔ right slider. `-` favours the left channel, `+` the right, center is
  normal stereo. Handy with the mixer to isolate one side of a stereo
  recording.

## Tone (equalizer)

- **Bass** (~60 Hz), **Mid** (~800 Hz), **Treble** (~6 kHz), each ±15 dB with
  a per-band `0` reset — implemented as ffmpeg `firequalizer`.

## Master level

- ±30…+12 dB output volume, `0 dB` reset.

## Channel mixer (sidebar)

- Per-channel gain sliders with **M**ute and **S**olo toggles (solo wins),
  for stereo material with different content per channel.
- **Center cut** subtracts the two channels from each other (`L−R / R−L`,
  then −6 dB), which removes content panned dead-center — often vocals or
  bass — leaving the sides.

## Resetting

**Reset all** in the FX window brings every effect back to defaults (speed is
kept).
