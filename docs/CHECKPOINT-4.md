# GlyphWave · Checkpoint 4

Open **Glyphwave.exe**, start a track in a Windows media player and click **Start Listening** or press **1**. From the source directory, run `cargo run --release`. For a silent demo with two simulated tracks, run `cargo run --release -- --mock`.

![Stage with mock playback](stage.png)

## Controls

| Action | Mouse | Keyboard |
| --- | --- | --- |
| Pause or resume | Center transport button | Space |
| Previous or next track | Left or right transport button | P or N |
| Seek | Click the bar or drag and release | Left or Right by five seconds |
| Adjust lyric timing per track | | [ or ] by 100 ms, up to ±2 seconds |
| Cycle Field and Waves | | B or Shift+B |
| Toggle fullscreen | | F or F11 |
| Toggle frame stats | | F3 |
| Open Settings | Gear | S |
| Go back | Upper left | Esc |

Hover over a control to see its shortcut or why it is unavailable. Hover over the seek bar for a timestamp. Dragging previews both the time readout and the clock for future lyric rendering. Releasing sends one seek. Changing tracks, losing focus, resizing or leaving Stage cancels a drag.

The dock stays visible by default. To hide it after four seconds of inactivity, add `auto_hide_dock = true` to `%APPDATA%\Glyphwave\config\glyphwave.toml` and restart. Move the pointer to bring it back.

Settings still opens the placeholder screen. Field and Waves are temporary backgrounds. Lyric retrieval and display start in Phase 5.

## Verification

- Exercised the dock in the release window against both the mock and a separate Windows MediaPlayer playlist of muted local WAV files. The test restricted Glyphwave to the test host with `--source powershell.exe`. No Spotify or browser player was tested.
- The Windows player's own position readings confirmed a click to 60.714 seconds, no jump while dragging, then a jump to 117.500 seconds on release. The paused arrow-key sequence moved from 0.790 to 5.790 seconds and back. The playlist index changed from 0 to 1 and back through both mouse and keyboard controls. Pause and resume worked with both inputs.
- The player disabled Previous on the first track. Glyphwave dimmed that button and enabled it on the second track. [View the Windows scrub preview](stage-scrub.png) or [the idle screen](stage-idle.png).
- Checked the gear and Esc navigation, offsets, background switching, 2560 × 1440 fullscreen and return to 1200 × 720. [The 60 × 20 grid](stage-small.png) keeps three-row targets and shortens the metadata.
- Formatting, Clippy with warnings denied, all **26 tests** and the Windows release build passed.

## Performance

The Windows release build averaged **239.98 FPS** over six one-second samples on Stage at 1920 × 1080, with a 14 px font, 240 FPS cap and VSync off. The Windows watcher was active with no matching session. Process CPU time was 2,609.375 ms over 5.112 seconds, about **2.13 ms per frame**. With focus removed, the app dropped to 10 FPS and used **79.77 MB** of working memory. The test desktop used a GeForce RTX 4090, OpenGL and a 360 Hz display. Laptop performance remains unmeasured.

## Rewind fix

A Windows player can report a new position while temporarily supplying zero for the duration and maximum seek time. GlyphWave now retains the last valid bounds for the same session and track, follows the new position and checks the current seek permission on each update. A fresh duration supersedes the previous one.

Reproduced the missing duration with a muted Windows player rewinding from 2:35 to 0:30 on a three-minute track. After the fix, the dock retained 3:00 and the next keyboard seek reached 0:35 while duration was still missing. Also verified mouse seeking during playback. All 28 tests passed.

## Slider position after release

When Windows sends a fresh timestamp with zero position, duration and maximum seek time together, the previous fix retained the length but lost the position. The dock now holds the released position until the worker reports the command result. For the same track, the clock follows the accepted seek through empty reports, advancing only during playback. A complete timeline takes precedence again as soon as it arrives.

A muted Windows test player published repeated all-zero updates for about one second after each drag. The old build showed zero while the player was at two minutes. Retesting the fix at 2:00, 0:30 and a deliberate 0:00 verified forward, backward and start-of-track jumps while paused and playing. All 30 tests passed.
