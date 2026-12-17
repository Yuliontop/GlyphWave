# GlyphWave · Checkpoint 5

Open **Glyphwave.exe**, play a song and select **Start Listening** or press **1**. The temporary timing view centers the active line and highlights the current word in mint. Try scrubbing the timeline, then use **[** or **]** to shift the lyrics by 100 ms per press. Each track remembers its own offset. The displayed playback time stays unchanged.

![Current word highlighted on the Stage](lyrics.png)

## Running locally

| Command | Behavior |
| --- | --- |
| `cargo run --release` | Follow Windows playback. Look up lyrics automatically on track changes, including from the menu. |
| `cargo run --release -- --offline` | Use the local cache only. |
| `cargo run --release -- --mock` | Run two silent simulated tracks with embedded lyrics and no network requests. |
| `cargo test ten_tracks -- --ignored --nocapture` | Run the ten-song live provider test separately. |

The executable accepts the same flags. For example, run `.\Glyphwave.exe --offline` from PowerShell in the executable's folder.

## What the timing view shows

- Enhanced LRC supplies explicit word times. For ordinary synced LRC, the app estimates word timing from syllable counts within each timed line. Blank timestamps and music-note lines leave a gap.
- Plain text is distributed across the song and marked **unsynced**. The dock also indicates when lyrics are loading or the song is instrumental.
- [Dragging the playhead](lyrics-scrub.png) previews the line at that point. [An offline miss](lyrics-offline.png) leaves the player controls available.
- Windows font support varies. The atlas can add up to 512 extra characters per song. Missing glyphs fall back to a question mark. The grid uses one cell per character and does not implement complex script shaping.

## Data and privacy

On cache misses, GlyphWave sends the detected title, artist, album when available and rounded duration to [LRCLIB](https://lrclib.net/docs). This can include videos that publish media metadata. No audio is uploaded. Use `--offline` to prevent network lookups. The cache lives under `%LOCALAPPDATA%\Glyphwave\cache\lyrics`. Successful results last 30 days and confirmed misses last one day. A 25 MB limit evicts least recently used entries. Network failures do not create negative entries.

## Verification

All **10 of 10** live queries returned parseable synchronized lines. The acceptance threshold was eight. Counts describe the provider responses during this run. They do not establish word-level accuracy for those recordings.

| Track | Artist | Parsed lines |
| --- | --- | ---: |
| Blinding Lights | The Weeknd | 37 |
| Shape of You | Ed Sheeran | 90 |
| Rolling in the Deep | Adele | 68 |
| Yellow | Coldplay | 37 |
| Billie Jean | Michael Jackson | 57 |
| bad guy | Billie Eilish | 49 |
| Bohemian Rhapsody | Queen | 50 |
| As It Was | Harry Styles | 37 |
| Smells Like Teen Spirit | Nirvana | 58 |
| Shake It Off | Taylor Swift | 69 |

A muted Windows test player published the metadata for Blinding Lights with a silent track. The live and offline runs both loaded 37 lines. A separate uncached offline track reached the missing-lyrics state. The mock test switched tracks, confirmed that a +100 ms adjustment was restored on return, reset the adjustment and dragged to 1:30.

For a separate playback timing check, a local spoken WAV had six known word onsets one second apart. The first captured frames showing the corresponding highlights were 12, 19, 8, 31, 19 and 11 ms after their cues, compared to interpolated Windows player readings. Capture cadence contributes to that delay. This checks rendering against the playback clock. It does not measure speaker latency or verify the ten commercial tracks by ear.

Formatting, Clippy with warnings denied, 42 local tests, the separate live test and the Windows release build passed. On a Windows desktop with an RTX 4090, OpenGL, VSync off and a 240 FPS cap, the 1920 × 1080 mock Stage averaged **239.99 FPS** across six samples. It used 2,218.75 ms of process CPU time over 5.109 seconds, about **1.81 ms per frame**. Paused and unfocused, the app dropped to 10 FPS and the working set was **74.82 MB**.

This checkpoint stops at the timing view. Kinetic typography and the complete Settings screen remain for later phases.
