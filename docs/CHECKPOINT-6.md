# GlyphWave · Checkpoint 6

Open **Glyphwave.exe**, start a song in your player, then choose **Start Listening** or press **1**. For an offline demonstration, run `.\Glyphwave.exe --mock` in the executable’s folder and press **1**. Drag the slider back to the beginning to see the first entrance. The demo is silent.

![Cinematic style with BEAT in large lettering and a mint highlight on the current word](stage6.png)

## Try it

| Control | Effect |
| --- | --- |
| Click the style in the top right or press **C** | Cycle Cinematic, Wild and Calm |
| **M** | Toggle Reduce motion |
| **R** | Toggle Reduce flashing, enabled by default |
| **F2** | Switch between the performance and the timing view |
| **[** and **]** | Show lyrics 100 ms later or earlier, respectively. Hold **Shift** for 500 ms steps. |
| **Space** | Pause or resume |
| **Esc** | Return to the menu |

GlyphWave remembers lyric timing per recording. Style and accessibility shortcuts affect the current session. To change startup defaults, edit `%APPDATA%\Glyphwave\config\glyphwave.toml`. Set `lyric_style` to `"calm"`, `"cinematic"` or `"wild"`. Both `reduce_flashing` and `reduce_motion` take a boolean. An optional `impact_words` array replaces the default emphasis vocabulary.

Cinematic now brings in words individually, crossfades the highlight and gives large words a soft sweep of light. The louder shake and zoom effects are available in Wild.

The first demo song runs for three minutes. “Feel the” types in, “BEAT” lands at 1.50 seconds and “through your body” follows at 2.60 seconds. The first line has explicit word timestamps. On the remaining lines, the app estimates word positions from line times. The countdown before the first chorus starts around 0:47. The repeated line returns around 0:50. Try seeking back to it while paused.

![The same phrase in the compact window](stage6-compact.png)

## Verification

- Formatting, strict Clippy, the Windows release build and 51 tests passed. The separately invoked live LRCLIB test was skipped. No new runtime dependencies were added.
- A silent mock run played through Night Signal and switched to Blue Hour. The test suite checks three styles across 60 × 20, 150 × 45 and 240 × 67 grids. It draws all 16,200 sampled lyric frames at the middle size, checks the protected control rows and compares the same frame before and after a backward seek.
- On this Windows desktop with an RTX 4090 and OpenGL, the final 1920 × 1080 run averaged **240.02 FPS** across six samples with VSync disabled and a 240 FPS cap. Process CPU time was 2,875 ms over 5.120 seconds, about **2.34 ms per frame**. Paused and unfocused, GlyphWave ran at 10 FPS with a **74.36 MB** working set. An earlier run averaged 236.96 FPS and 2.43 ms per frame.
- To build from source, use `cargo run --release` or `cargo run --release -- --mock`. The app still uses the two existing backgrounds. This checkpoint covers the lyric performance. The Settings screen remains a placeholder.

## Follow-up verification

A muted 178-second Windows test source loaded a cached song with 74 line cues. A one-second delay moved the first cue from 11.40 to 12.40 seconds on the playback clock. The first bright frame in the capture was at 12.44 seconds with about 90 ms between samples. This verifies display timing against the clock. The ideal offset depends on the recording and still needs a listening check.

The updated 1080p release held 240 FPS over six samples, using about 2.52 ms of process CPU time per frame and 74.56 MB of idle working set on the same desktop.
