# How PC Pressure scores your PC

Every score is a **PSI (Performance Strength Index)**. Higher means faster. PSI is a
score, not a physical measurement. This page explains exactly how each one is calculated,
and the raw numbers behind it are always shown next to it.

Scores from the web version and the download version are **not comparable**: the browser
adds overhead and limits some tests. Compare web results only with other web results.

## GPU PSI

**GPU PSI = average frames per second × 100.**

The GPU test renders a fixed 3D scene at 1920 × 1080, whatever your window or monitor size:

- About 25,600 animated pistons around a glowing core, lit per pixel by 24 moving lights,
  with procedural surface detail.
- A full-screen pass that ray-marches lit haze (64 steps per pixel) and applies filmic
  tone mapping.

The scene's animation advances by a fixed 1/60 s per frame, so every run draws the same
sequence of images no matter how fast your GPU is. Frames are drawn off-screen as fast as
the GPU allows; vertical sync is turned off for the test.

How long it runs:

| Length | Warm-up (not scored) | Measured |
| --- | --- | --- |
| Quick | 5 s | 25 s |
| Full | 10 s | 90 s |

Each frame is timed from when the GPU could start it (the later of when it was submitted
and when the previous frame finished) to when the GPU reported it done. From those times:

- **Average fps** = frames measured ÷ total measured frame time.
- **1% low fps** = 1 ÷ the average time of the slowest 1% of frames. This shows stutter
  that an average hides.

## CPU PSI

**CPU PSI = work units completed per second ÷ 10.**

A work unit is a fixed piece of mixed work, the same every time:

1. Sorting 4,096 random integers.
2. Simulating 40 bodies pulling on each other under gravity, for 6 steps.
3. Run-length encoding 4,096 bytes.

There are two CPU tests:

- **Single-core**: one thread runs work units back to back.
- **Multi-core**: one thread per logical processor, all running at once. Its units per
  second are the total across every thread.

Each runs for a 1-second warm-up (not scored), then 10 s (Quick) or 30 s (Full).

The web version runs only the single-core test, in short slices between frames. Only the
time spent working is counted, so drawing the page doesn't lower the score.

## Changes to scoring

If a test or formula ever changes, the test version will change too, and results from
different versions will be kept apart.
