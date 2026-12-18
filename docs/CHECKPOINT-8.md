# Phase 8 · Settings

[Open GlyphWave](../../Glyphwave.exe) and select **Settings** or press **2** on the main menu. From the stage, press **S** or click the gear. [Watch the silent walkthrough](../../Glyphwave-settings.mp4).

Changes take effect as you edit them. The upper-right indicator shows the save status. **Esc** returns to the screen you came from. While editing a value, **Esc** cancels the edit first.

| Control | Action |
| --- | --- |
| Mouse wheel or ↑ ↓ | Move through the settings |
| Click a section, Tab or Shift+Tab | Jump between groups |
| ← → or the arrows on a row | Adjust a value or cycle choices |
| Enter or click the value | Toggle, select or edit |
| I | Read the full explanation even in compact windows |
| Home or End | Jump to Display or About |

## What to try

- **Display** selects the frame cap, VSync, font size, palette, glow, scanlines and FPS display. Press **Enter** on Frame rate to type 10–1000 FPS, then **Enter** again. VSync can limit the actual rate. Custom accent accepts six hex digits. Very dark accents are lightened where necessary for readable controls.
- **Background** previews all ten scenes. Click the preview or its arrows and move your cursor over the image. Motion amount scales scene movement independently of lyric style. The album art preference is saved for Phase 9. Importing, managing images and rendering album art are reserved for that phase.
- **Lyrics** includes style, size, dimming around text, global offset, translations and providers. Global offset adds to the existing per-song adjustment. Positive offsets advance lyrics. Smaller windows limit maximum lyric size. Translations appear when a matching NetEase sheet includes timed translated lines. Older cached sheets can lack this data.
- **Providers** start with LRCLIB, then optional NetEase if no timed lyrics were found. NetEase uses unofficial endpoints and receives the artist and title. Moving it first queries it for each eligible lookup when enabled. Switching a provider off skips its cache as well as new requests. **N** toggles NetEase while in Settings.
- **Playback** follows Windows automatically or pins an active app by its Windows identifier. A closed pinned player stays selected. Pick Auto to resume discovery. The current build has no Spotify Web API feature. Spotify can still appear through Windows media sessions.
- **Accessibility** includes reduced flashing, reduced motion and high-contrast lyrics. **About** lists the build, data sources and font license.

## Files and recovery

Windows stores preferences in `%APPDATA%\Glyphwave\config\glyphwave.toml`. Stage shortcuts for scene, style, frame rate, font, VSync, FPS display and accessibility now save their changes too. Missing settings get defaults. A malformed file or unsupported version uses defaults. The first edit saves the original next to the replacement as `glyphwave.invalid-<timestamp>.toml`.

To test with separate settings, run `.\Glyphwave.exe --mock --config .\demo.toml`. The demo is silent.

## Verification

Formatting, strict Clippy and 78 automated tests passed. Two live provider tests were skipped. Translation alignment and provider ordering were checked with local test data. A desktop run in offline mode selected an available Windows app using an isolated configuration.

The silent demo restored a custom 165 FPS limit, VSync off, 15 px font, Ember Pit, Lively motion, Wild style and reduced motion on restart. Desktop checks also covered 480×320 and 1200×720 windows, a black custom accent, glow and scanlines. The test configuration was separate from the normal user profile.

With Midnight Ridge at 1920×1080 on this RTX 4090 desktop, the packaged build averaged 239.99 FPS with VSync off and a 240 FPS cap, using about 1.34 ms of process CPU per frame. The paused, unfocused working set was 78.24 MB. Laptop performance remains unmeasured.
