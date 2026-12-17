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
