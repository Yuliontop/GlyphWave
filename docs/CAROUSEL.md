# GlyphWave · Lyric carousel

[Open the Windows build](../../Glyphwave.exe) and select **Start Listening**. To see the demo, run `.\Glyphwave.exe --mock` and press **1**. The demo is silent. Its first line includes explicit word timings and the next lines have only line timestamps.

![The current line centered between dimmed lyrics](carousel.png)

| Timing supplied by the source | Stage behavior |
| --- | --- |
| Line timestamps | The full line stays readable as a soft highlight passes over each word. Timing is estimated from syllables. |
| Every word timestamped | The highlight follows the sung word. Cinematic and Wild can reveal one emphasized word in place. |
| No timing, or a longer video with a different running time | Scroll manually with the mouse wheel or **↑** and **↓**. The dock says **unsynced**. |

## Text styles

Press **C** to cycle styles during playback. In the silent demo, press **N** on the stage for *Blue Hour*. Watch the repeated sounds at 5 and 9 seconds and the held word at 7 seconds. [Compare the same passage in all three styles](../../Glyphwave-text-styles.mp4).

- **Calm** keeps the reading highlight and full text.
- **Cinematic** gently enlarges selected words. When there is enough time and the line has complete word timing, faint dots give way to letters at the word cue.
- **Wild** emphasizes more words and briefly splits the colors of a written stutter like “Y-y-you”. Other words keep their positions.

Size and stutter effects follow each word’s cue. Manual lyrics stay plain. **M** switches off animated scrolling and decorative effects, and fades each word as a unit. **R** toggles reduced flashing. It defaults to one soft color split per stutter.

## Timing

[Watch the seven-second example](../../Glyphwave-word-light.mp4) or seek to **1:02** in *Night Signal*. The last word reaches full brightness just before **1:09**. Explicit timestamps anchor the transitions wherever they appear. Between those points, the light moves at an estimated pace and may differ from the singer’s phrasing.

**F2** opens the timing view. Use **[** to delay lyrics or **]** to advance them by 100 ms. Hold **Shift** for 500 ms steps.

![Word highlight in the opening demo line](carousel-word.png)

## Sources

LRCLIB is the first source by default. Change the provider order in [Settings](CHECKPOINT-8.md). Enable or disable the experimental NetEase fallback in Settings by clicking the NetEase row or pressing **N**. The preference is stored as `netease_enabled` in `%APPDATA%\Glyphwave\config\glyphwave.toml` and is off by default on new installations. The fallback sends the song title and artist to NetEase if the primary lookup has no timed result. Its unofficial endpoints may stop working. Turning it off skips the provider and its cached results. Re-enable it to read those results again. Run with `--offline` for cache-only playback.

## Checks

The progressive highlighting build passed formatting, strict Clippy and 71 automated tests. Two live provider tests were skipped. The silent demo averaged 239.98 FPS at 1080p with a 240 FPS cap and VSync off on this RTX 4090 desktop. It used about 2.10 ms of process CPU time per frame and 78.07 MB of idle working set.

![Portrait layout with wrapped lines](carousel-portrait.png)
