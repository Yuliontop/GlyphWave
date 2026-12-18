# GlyphWave · Lyric carousel

[Open the Windows build](../../Glyphwave.exe) and select **Start Listening**. To see the demo, run `.\Glyphwave.exe --mock` and press **1**. The demo is silent. Its first line includes explicit word timings and the next lines have only line timestamps.

![The current line centered between dimmed lyrics](carousel.png)

| Timing supplied by the source | Stage behavior |
| --- | --- |
| Line timestamps | The entire line lights up together. |
| Every word timestamped | The full line stays visible. Mint follows the current word in Cinematic mode. |
| No timing, or a longer video with a different running time | Scroll manually with the mouse wheel or **↑** and **↓**. The dock says **unsynced**. |

**C** changes the accent and transition speed. **M** switches off animated scrolling. **F2** opens the timing view. Use **[** to delay lyrics or **]** to advance them by 100 ms. Hold **Shift** for 500 ms steps.

![Word highlight in the opening demo line](carousel-word.png)

## Sources

LRCLIB is the first source. Enable or disable the experimental NetEase fallback in Settings by clicking the NetEase row or pressing **N**. The preference is stored as `netease_enabled` in `%APPDATA%\Glyphwave\config\glyphwave.toml` and is off by default on new installations. The fallback sends the song title and artist to NetEase if the primary lookup has no timed result. Its unofficial endpoints may stop working. Turning it off stops new NetEase requests. Previously cached results remain readable. Run with `--offline` for cache-only playback.

## Checks

The Windows release passed formatting, strict Clippy and 63 automated tests. A separate live NetEase test returned timed lyrics. A muted Windows player test with a longer video duration loaded 46 lines for manual reading. The 1080p mock run averaged 238.56 FPS with a 240 FPS cap and VSync off on this RTX 4090 desktop. It used about 2.10 ms of process CPU time per frame and 74.47 MB of idle working set.

![Portrait layout with wrapped lines](carousel-portrait.png)
