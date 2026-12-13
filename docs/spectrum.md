# The spectrum analyzer

The **spectrum strip** at the bottom of the Translop window shows *what
frequencies the music contains* at the moment you ask for it. Musicians use
it to see which register carries the music, spot bass notes vs melody, and
decide which region to slow down or loop next.

## How to use it

- Click the **4-bar icon button** in the toolbar (or `Spectrum > Analyse at
  play position`) to analyse from the current play-cursor position.
- The analysis runs in the background; once ready the strip fills with bars
  and the status line reports "Spectrum updated for the play position".
- Re-run it any time — each run replaces the previous picture, always taken
  from **where the cursor sits**.

## How it works

1. **Sample window** — a 3-second slice is extracted (by `ffmpeg`) starting
   at the play-cursor position, converted to mono at 22050 Hz;
2. **FFT** — the slice is cut into overlapping frames and run through an FFT
   (fast Fourier transform), which converts sound from "volume over time"
   into "energy per frequency";
3. **Banding** — the frequency range 30 Hz – 18 kHz is divided into 160
   columns **log-spaced**, like piano keys: equal *distance* means equal
   *musical interval*. Each column is the average energy of all FFT bins
   inside its band;
4. **Normalising** — columns are scaled so the loudest band reaches the top
   of the strip (with a square-root soft curve so mid-level content stays
   readable).

Nothing is invented between steps: the strip is a plain picture of the
averaged frequency energy, in track order left = low frequencies (bass), right =
high (cymbals, breath).

## What it shows

- **Height of a bar** = relative loudness of that frequency band, loudest
  band = full height.
- **Position** = logarithmic frequency, with tick marks at the musical
  landmarks 100 / 200 / 500 / 1k / 2k / 5k / 10k Hz at the strip's lower edge.
- **A tall left region** = bass-heavy material; **peaks around the middle** =
  vocal/melody register; **the strip staying low right** = little treble
  content (useful to spot muted or filtered recordings).
- Because it is taken around the play cursor it answers questions like
  *"which frequencies live in this section I'm about to loop?"* or *"where
  does the bass come in?"* — move the cursor and re-run to compare sections.
