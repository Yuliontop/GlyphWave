# Phase 9 · Images and album art

[Launch GlyphWave](../../Glyphwave.exe) · [Watch the silent walkthrough](../../Glyphwave-images.mp4)

## Import an image

Open **Settings → Background → Import image** or drop a PNG, JPEG, BMP, GIF or WebP onto the window. Choose a framing mode and a character ramp. Click or drag the sliders, or use ↑ ↓ to select a row and ← → to adjust it. **R** resets the draft. **S** saves the image and uses it immediately. **Esc** cancels an unsaved edit.

- **Fill** crops the edges. **Fit** centers the whole picture. **Fit right** leaves space on the left for lyrics.
- Adjust brightness, contrast, gamma and saturation. Choose the original colors or a theme tint. The global display palette still applies. Try **Edge detail** for strong outlines and **Dithering** for smoother tones.
- Living effects start off for imports. Set an amount to zero to disable that effect. Weather needs a smooth region connected to the top edge. Glitch pulses respond to high lyric intensity. Reduce flashing disables sparkle and glitch. Reduce motion holds the first animation frame and disables procedural movement.
- **Manage images** lets you browse with ↑ ↓, apply with **Enter**, edit with **E**, or remove with **Delete** and confirmation. Removing hides the app copy in a recoverable folder and leaves the original alone. It does not reclaim disk space.
- Press **B** or **Shift+B** on the listening screen to cycle between built-in scenes, saved imports and Album art.

## Follow the current track

Turn on **Album art** in Background. **Album art style** edits the shared cover settings. Save to apply the style and enable the scene. GlyphWave reads the active Windows media thumbnail in memory. When a player supplies no usable image, Midnight Ridge plays automatically. For a silent demo, run `Glyphwave.exe --mock`, enable Album art, start listening and press **N** to switch between the two tracks.

## Storage and limits

Each saved image gets a folder under the Glyphwave application data directory in `backgrounds/<uuid>`. Sources are normalized to PNG frames with a long edge of at most 1600 px, plus original frame delays and editable settings. A custom `--config path.toml` uses `path.backgrounds` alongside the file. Use `--import "path to file"` to launch into a draft.

Files are limited to 48 MiB and 32 megapixels. Animations are limited to 600 frames, 96 MiB of decoded pixels and 80 MiB of converted tiles. Large grids can hit the tile limit. Try a larger font or shorter clip. Album thumbnails are capped at 12 MiB.

## Verification

- Formatting, strict Clippy and release build passed. The test suite passed 86 tests with two existing tests ignored.
- Checked native file selection, slider dragging, compact layout, saving, editing after restart, confirmed removal, Windows thumbnail display and fallback between mock tracks. A local JPEG took 59 ms to decode, resize and convert for the preview. Animated GIF and WebP samples each yielded 18 frames. The timing test covers unequal delays and looping.
- Converting a 1600 × 1600 image to 200 × 100 cells with edges and dithering took 2.79 ms in release mode.
- At 1920 × 1080 with a 240 × 67 grid, VSync off, Wild style, album art and layered effects, the final release recorded 239.85–240.20 FPS over the steady interval. Process CPU time was 1375 ms over 5.107 seconds, about 1.12 ms per frame. Paused and unfocused, it dropped to 10 FPS and used 83.3 MB of working memory. This machine uses an RTX 4090. Large animations can use more memory.
