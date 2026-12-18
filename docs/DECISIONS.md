# Decisions

## Phase 0

- Use stable Rust and the generated 2024 edition. Add dependencies when their phase needs them. The empty modules reserve the layout in SPEC.md.
- Use the same wgpu surface for the initial black window and the later grid. Wait for events while static.
- Create a versioned file with display defaults on first launch. Preserve unreadable or incompatible files and use defaults in memory. Other settings will join their corresponding features.
- Keep video import outside v1. Revisit codec dependencies if video becomes a requirement.

## Phase 1

- Use [JetBrains Mono Regular](https://github.com/JetBrains/JetBrainsMono) with its bundled OFL. Rasterize the three missing stars from simple original polygons. Reserve index zero for transparency and index one for a real space.
- Derive width from rounded font advance and height from 1.15 times the font size. Center the grid in leftover pixels and sample coverage with integer texture loads. A single 12-byte instance stores glyph, flags, padding and two RGBA colors.
- Prefer wgpu OpenGL on Windows after measuring lower working sets here than with DX12 or Vulkan. Retry the primary backends on initialization failure. Set WGPU_BACKEND to override. Other platforms start with primary backends.
- Use an absolute monotonic clock for the test pattern. Switch caps, VSync, F3 and font size in memory only. The display settings file accepts custom caps from 10 through 1000. The test pattern has no player, so an unfocused window idles at 10 FPS.
- Read the full [measurement notes](CHECKPOINT-1.md) for the hardware and sampling limits.

## Phase 2

- Use an original seven-row FIGlet font for the wordmark and labels. Pack pairs of rows into half blocks for buttons. Switch to plain text when the artwork and its selection brackets cannot fit.
- Drive field animation with elapsed time and 3D simplex noise. Record pointer samples as they arrive to retain short strokes between redraws. Limit concurrent ripples to five.
- Retain the Phase 1 renderer under `--pattern`. Give plain 1, 2 and 3 to menu actions and use Shift with the numbered keys for the frame caps.
- Keep the status line static until Phase 3. Escape from Settings returns to its caller. Stage has a temporary Settings link and S shortcut until the playback dock arrives.

## Phase 3

- The revised menu uses smaller FIGlet lettering and anchors the wordmark at top left and actions at bottom left. Compact layouts fall back to ordinary lettering.
- Collect [Windows media sessions](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) on a dedicated thread with a single-thread Tokio runtime. Use a watch channel for the latest coherent metadata and playback state so a minimized window never builds up a queue of stale updates.
- Prefer the current playing session, then another playing session, then a paused one. Allow an explicit source ID for isolated testing. Wake on session changes and check every 300 ms for metadata, position or state changes.
- Convert the Windows position timestamp to a monotonic anchor. Snap on new tracks, pauses and seeks larger than 400 ms. Ease smaller corrections over 250 ms. Persist track-specific lyric offsets separately from the displayed playhead.
- Keep test playback controls restricted to mock mode until Phase 4. The [checkpoint notes](CHECKPOINT-3.md) include the measured timing and the player-dependent seek limitation.

## Phase 4

- Keep the menu unchanged. Use a second instance of Field for the Stage, with a wider, dimmer band and no menu cursor trails. The existing wave pattern supplies a second temporary background so both cycling shortcuts work before the scene library arrives.
- Draw the five transport and settings symbols as pairs of atlas cells. The same layout drives rendering and input, with three rows of clickable area even at the smallest supported grid. At narrow widths prioritize the transport, time and title over the artist.
- Check the selected Windows session's capabilities before enabling a control. Check again in the media worker, which rejects requests from older track generations. Use separate play or pause commands when the player lacks a toggle.
- On drag, preview the prospective time locally, applying lyric offsets only to the scene clock. Send one absolute seek on release. When Windows acknowledges a seek but repeats an identical timeline, extrapolate from the accepted target until it publishes a fresh timestamp or position. External seeks still depend on updates from the player.
- The gear and S open the existing Settings placeholder. Set `auto_hide_dock = true` in the TOML file to enable the four-second timeout. The default keeps the dock visible.

## Phase 5

- Run the provider and cache on a separate current-thread Tokio runtime. Coalesce requests, cancel superseded lookups and only accept results from the current track generation. The existing playback thread can continue processing seeks during a request.
- Use [LRCLIB's documented API](https://lrclib.net/docs) with a versioned desktop client identifier. No repository URL is configured. Space calls by at least 800 ms and honor provider cooldowns. Use the original title first, then a cleaned title and a search. Prefer synced results and reject known length discrepancies over three seconds.
- Cache the raw provider payload, including the normalized key for collision checks. Keep creation time in JSON and update file modification time for LRU eviction. A cache-only flag allows offline playback. Mock lyrics bypass the provider.
- Interpret positive LRC file offsets as displaying earlier. Per-track and global user adjustments remain on the display clock. Keep the selected word visible through a pending seek and reuse the existing protections against empty Windows reports.
- Keep the preview at regular cell size with a mint highlight. Render extra lyric characters in a bounded extension of the existing atlas, built off the render thread. Continue to use one GPU draw call.

## Phase 6

- Prepare three deterministic scores on the lyrics worker. Cache the FIGlet art for each distinct hero and share it across styles. Rebuild layout in song order on a seek, resize or style change. The same track, time, style and window size produce the same lyric frame.
- Give an impact word following an article one extra point when only line timing is available. This lets “the beat” stand out in the example even without an explicit hold. Treat repeated lines as chorus candidates. Use the calm score for plain, unsynced text.
- Reserve rectangles for complete phrases, including chunks yet to enter. With at most two live phrases, the free regions above, below and beside the previous rectangle suffice. Prefer a smaller face if a large one would use the last transition row. If space runs out, retire the older phrase first. If a single phrase cannot fit at regular size, prioritize the current chunk.
- Store double-resolution ASCII in the existing atlas. A flag identifies each quadrant and a small vertical offset animates letters between rows. Custom characters use the existing overflow slots. Stage shake moves the scene and lyrics together while the controls stay fixed.
- Default to Cinematic with Reduce flashing enabled. The brief landing accent peaks at 18% above the resting color in this mode. Normal playback places heroes at least four seconds apart, or two seconds in Wild. Reduce motion removes the accent, shake and idle movement. The controls change this session only. Keep the timing view on F2 for checking lyric offsets.

## Phase 6 follow-up · Timing and motion

- A line timestamp locates the line. It cannot tell us precisely when each word is sung. Spread estimated word positions over 96% of the available interval instead of 85%, preserving explicit stamps and the exact next line boundary.
- Keep grouping words for layout. Reveal each word on its own cue and size the entrance to the time available. Crossfade highlights and use fractional pixel motion with interpolation inside the glyph. Reserve fade time when two fast lines follow in succession.
- Cinematic uses a soft sweep on large words. Keep scrambled glyphs, stepped zoom and camera shake in Wild. Reduce motion still disables displacement. Fade the local background and halo with the letters.
- Apply track adjustments to the lyric clock only. Store them under the same normalized recording key as the lyrics and fall back to the old metadata key when needed. Keep individual listening choices in the local cache.

## Phase 6 revision · Lyric carousel

- Replace scattered lyrics with a stable, left-aligned column. Reserve the header and dock, wrap at word boundaries, center the current block and fade the lines above and below. Compute the scroll from song time so pausing and rewinding reproduce the same frame.
- Highlight a whole line unless every word in that line has its own timestamp. Do not rely on syllable estimates for karaoke. Display plain lyrics as a manual reading view. For an exact artist and title match with a video 3 to 120 seconds longer than the recording, the fallback can supply text for manual reading only.
- Reuse the existing grid draw. Render ASCII at two or three times the original resolution, interpolate fractional row motion and retain the background glyph under each letter. The original title treatment remains available for missing lyrics and instrumental tracks.
- Use LRCLIB first. Check the optional NetEase source on misses, errors and plain results. Cache each source separately so a negative primary entry cannot block a secondary lookup. Keep the primary text on fallback errors. Neither offline mode nor the silent demo makes a provider request.

## Phase 6 revision · Carousel text styles

- Keep the original word index selected by the lyric scorer before phrase splitting. Cinematic and Wild each accent at most one word per line. A written stutter takes precedence over a size accent in Wild.
- Reserve every letter position during wrapping. For complete word timing, reveal accented words lasting at least 340 ms during the first 40% of their cue, up to 460 ms. Keep short words and line-timed lyrics fully readable. Use the playback clock so pausing, seeking and looping reproduce the effect.
- Store a local size or color split value in an unused byte of the opaque carousel glyph. Sample within that glyph in the existing shader. Keep the visualizer unchanged until Phase 7.
- Reduce motion bypasses both treatments. Reduce flashing uses a single smooth split instead of repeated pulses.

## Phase 6 revision · Progressive word highlighting

- Extend the reading highlight to line-timed lyrics in all three styles. Use the existing syllable-weighted intervals between timestamp anchors. Keep words legible and give the final estimated word up to 180 ms at full brightness before the line ends.
- Overlap letter fades within each word, then ease the accent to white as the next word lights up. Use a single fade for each word with reduced motion. Keep true word timestamps and the existing eight-second line cap for long gaps.
- Align size accents and written stutters with the highlighted word. Keep the decorative type-on effect exclusive to fully timestamped lines. Manual reading remains independent of playback.

## Phase 7 · Built-in backgrounds

- Use Midnight Ridge at launch and retain Field and Waves after the eight new scenes. Keep the current menu independent. The stage picker and keyboard share the same ordered list and wrap in both directions.
- Advance the scene clock by elapsed time scaled by style, motion preference and smoothed lyric intensity. Keep the playback clock independent so changing the scene or style cannot move a lyric cue. Use the existing full-color palette, with warmer fire and lantern highlights.
- Reserve preferred zones for title cards. Keep the approved carousel stable and feather a darker reading area around the actual text. Limit Assemble, Rain, Bloom, Shatter, Wipe and Sink to title cards. Calm and reduced motion use gentle fades.
- Use the existing glyph atlas and grid. The fire steps a heat field at fixed intervals. Other scenes use time-dependent functions, bounded events and stable procedural samples. Render all scenery locally with no new assets or network calls.

[Controls and measurements](CHECKPOINT-7.md)

## Phase 8 · Settings and live preferences

- Keep the grouped list, contextual help and live preview in the existing cell renderer. The preview owns its own animation state. Narrow windows keep the list and show a smaller preview in Background. Press I to read explanations in compact layouts.
- Share settings between the stage shortcuts and the settings panel. Serialize updates through one writer, replace the file after the write completes and drain queued edits when closing. Retain missing-key defaults, unrecognized settings and standalone comments. Back up invalid files on the first edit.
- Adjust display effects in the glyph shader. Font rasterization stays on the atlas worker. The lyric size control changes carousel wrapping separately from the UI font. The accessibility controls keep the existing text and scene behavior and can increase contrast.
- Pin a Windows playback source by its app identifier. Use the session worker to enumerate and select apps. Apply provider preferences before cache and network lookup. Preserve source timestamps when matching nearby translated lines.
- Save the album art preference for Phase 9. Keep image import and management explicitly unavailable until the converter is built. [Settings controls and verification](CHECKPOINT-8.md).

## Phase 9 · Image backgrounds and album covers

- Keep the editor and library in the same cell renderer as Settings. Use the native picker or a file drop. Read the parent handle on the window thread before handing the dialog to its own thread.
- Keep each import in a UUID folder under the application data directory. Normalize orientation and save lossless RGBA PNG frames at up to 1600 pixels on the long edge. Store frame durations separately. Save the settings manifest last so partial imports stay out of the library. Removing an import moves the app copy into a folder prefixed with `removed-` for recovery. The original stays untouched.
- Decode and convert on a worker. Cache by source identity, dimensions, tone controls and monochrome tint. Discard superseded previews. Apply motion to the cached tiles, leaving GIF and WebP playback at source speed. Reduce motion freezes playback and procedural effects. Reduce flashing disables sparkle and glitch pulses. User-supplied animations may still contain flashing.
- Request Windows thumbnails on demand, scoped to the current media session track. Keep artwork in memory and use Midnight Ridge when the player supplies no usable cover. Default to fitting square covers toward the right to preserve the lyric column. Imported files default to a centered crop with procedural effects off.
- The silent mock tracks exercise both cases. Night Signal uses an original sunset test pattern. Blue Hour has no thumbnail. MP4 and WebM import remain possible future work requiring video decoding. No video decoder ships with the app.

[Image studio controls and verification](CHECKPOINT-9.md)

## Phase 10 playback sources

- Native playback stays available without a Spotify developer account. Windows resolves opaque application IDs through AppsFolder for display and keeps the original identifier for pinning. Linux selects among MPRIS sessions. macOS remembers observed bundle IDs and waits when a pinned app loses Now Playing.
- The optional `spotify` feature uses an explicit browser sign-in with PKCE and a loopback callback. Only the client ID is a settings value. A native pin ends the remote connection. Missing remote playback falls back to system detection.
- NetEase remains opt-in for new profiles. Existing provider choices are preserved. The settings explain which queries share track metadata.

[Setup and hardware checks](TESTING.md)
