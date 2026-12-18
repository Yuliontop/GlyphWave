# Phase 7 · Built-in backgrounds

[Open GlyphWave](../../Glyphwave.exe) and choose **Start Listening**. For the silent demo, run `.\Glyphwave.exe --mock` and press **1**. [Watch the scene tour](../../Glyphwave-backgrounds.mp4) or [compare the three styles on Ember Pit](../../Glyphwave-background-styles.mp4).

## Controls

- **B** or click the scene name to advance. **Shift+B** or Shift-click goes back. The list wraps in both directions. Field and Waves follow the eight new scenes.
- **C** or click the style name. Calm reduces motion, density and brightness. Cinematic adds layered motion and occasional events. Wild increases speed and the response to dense lyrics, with extra details such as a second meteor or star trails.
- **M** reduces scene speed to 30%, removes decorative text motion and keeps the reading highlight. **R** toggles reduced flashing, enabled by default. Night Rain skips lightning when either reduction is enabled.
- Move the pointer to interact. Scene and style choices apply to this session. A fresh launch starts at Midnight Ridge. The menu still uses its own Field.

## What to look for

| Scene | Interaction and motion |
| --- | --- |
| Midnight Ridge | Layered peaks shift at different rates. Shooting stars cross the sky more often during busy passages. |
| The Watcher | The pupil follows the pointer, the eyelids sometimes double-blink, and the iris rotates with intensity. |
| Ember Pit | Moving close to the fire pushes it aside. A heat simulation drives the flame shapes and embers drift upward. |
| Night Rain | The pointer shelters a small patch of the street. Rain falls at different depths over slowly changing windows. |
| Tidewater | The pointer lifts the waves under a broken column of moonlight. |
| Aurora | Two curtains of colored light sway above the pine trees and shift with the pointer. |
| Deep Drift | Steer the center of the starfield. Near stars leave trails in Wild. |
| Lantern Pond | Sweep the pointer over the water to leave expanding rings among the lanterns and fireflies. |

The visual response uses lyric density over the past four seconds and a short boost on emphasized words. No audio capture is involved. The stage keeps the scrolling lyrics and dims the scene around the text. On missing or instrumental lyrics, the short title card uses scene-specific entrances and exits in the available space.

## Verification

Formatting, strict Clippy and 74 automated tests passed. Two live lyrics-provider tests were skipped. Automated checks covered scene cycling and resizing from 60×20 to 400×120 cells, portrait layout, title moves, lyric zones, and changes in speed with style, energy and reduced motion. Desktop captures included 1200×720 and 480×320 windows.

The packaged Windows build ran the silent demo at 1920×1080 on an RTX 4090 desktop with VSync off and a 240 FPS cap. Each row uses a three-second sample after warmup. CPU time is process CPU divided by estimated frames from the observed frame rate. The paused, unfocused process used about 76–78 MB. Laptop performance remains unmeasured.

| Scene | FPS | CPU ms/frame |
| --- | ---: | ---: |
| Midnight Ridge | 234.63 | 1.11 |
| The Watcher | 239.99 | 1.30 |
| Ember Pit | 240.01 | 0.85 |
| Night Rain | 240.02 | 1.26 |
| Tidewater | 239.98 | 1.28 |
| Aurora | 240.06 | 1.41 |
| Deep Drift | 240.03 | 1.84 |
| Lantern Pond | 239.99 | 1.69 |
| Field | 239.95 | 2.51 |
| Waves | 239.38 | 1.37 |

The click cycle measured Night Rain twice. The second sample averaged 240.04 FPS and 1.12 ms/frame. A separate keyboard run reached Waves after nine presses of **B**. Midnight Ridge averaged 240.12 FPS and 2.45 ms/frame in that run.
