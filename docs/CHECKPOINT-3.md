# GlyphWave · Checkpoint 3

Open Glyphwave.exe or run `cargo run --release`. The Windows media watcher starts immediately. The lower left status shows playback state, elapsed time, duration, source, title and artist as space permits. The three smaller buttons use the mouse, Up / Down and Enter, or 1 / 2 / 3. Esc returns from Stage or Settings.

![Updated left-aligned menu with a Windows media session](now-playing.png)

## Developer controls

- `cargo run --release -- --mock` runs two silent simulated tracks with embedded LRC. Enter Stage with 1. Space pauses or resumes, Left / Right seek five seconds, and N / P change tracks. These playback shortcuts only affect the mock at this checkpoint. The real control dock and lyric rendering belong to later phases.
- `--source powershell.exe` restricts Windows detection to an exact source app ID. Omit the argument for normal automatic selection. The screenshot shows PowerShell because it hosted the test player.
- `--trace-sync` opt-in logging includes song titles, playback state and position in milliseconds. Leave it off for normal use.
- `lyric_offset_ms` in the TOML file controls the global lyric timing offset. On Stage, [ and ] adjust the per-track offset in 50 ms steps. Each is limited to ±2 seconds. Offsets affect lyric timing and leave the displayed media time unchanged.
- `--pattern` still opens the Phase 1 renderer. F3, V, minus/plus and Shift with 1–6 remain available.

## Windows playback results

A separate Windows MediaPlayer played muted, locally generated WAV tracks through the Windows media session. The test used a source filter to avoid switching to unrelated players when paused. The harness compared the render thread's interpolated clock against timestamped readings of the player's PlaybackSession.Position, linearly interpolated between adjacent readings. It did not measure sound-device latency.

During the uninterrupted 180-second track, all **579 comparisons** were within ±150 ms. The mean absolute difference was **0.74 ms**, the median was **0.26 ms** and the largest was **13.86 ms**. The first observation was at 0.17 seconds and the last at 179.89 seconds. The final paused reading was 180.00 seconds. [View the drift measurements](drift.csv).

| Action | Time to first matching Glyphwave sample |
| --- | ---: |
| Start | 111 ms |
| Pause | 3 ms |
| Resume | 72 ms |
| Change track | 197 ms |
| Seek during playback, with prompt timeline publication | 246 ms |

The one-second seek target depends on what the player publishes. In a separate run the test player's default Windows integration continued to report the old position until pause, confirmed by a second Windows session reader. Glyphwave saw that seek after 1.22 seconds. A paused seek appeared after 1.29 seconds on resume. With the same player publishing its actual playback position on seek, Glyphwave updated 187 ms after publication. Results apply to this test player. Spotify and browser sessions were not individually benchmarked.

## Performance and checks

On Windows x64 with a GeForce RTX 4090, 360 Hz display, OpenGL, 1920 × 1080 client, 14 px font, VSync off and a 240 FPS limit, the menu averaged **239.99 FPS** across six one-second samples. The worker was running with no matching player. Process CPU time was 2,250 ms over 5.115 seconds, about **1.83 ms per frame**. Idle working set was **79.55 MB** and unfocused refresh was 10 FPS. These are desktop measurements.

All 22 tests, formatting and Clippy with warnings denied passed on Windows. The mock controls were also exercised in the release window. Other native backends and hosted CI were not run.
