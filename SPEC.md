# GLYPHWAVE: Build Spec for the Coding Agent

> **Working title:** Glyphwave. It's an ASCII-art lyric visualizer for whatever music is already playing on the computer. Rename it whenever you like.
>
> **Who reads this:** Codex or Claude Code, working in an empty repo.
> **How to use it:** Put this file at the repo root as `SPEC.md`. Then tell the agent: *"Read SPEC.md fully, then do Phase 0 and Phase 1 only. Stop at the Phase 1 checkpoint and show me."*

---

## 0. Rules for the agent (read these first)

1. **Work one phase at a time, in order** (section 10). Each phase ends with acceptance criteria and a **CHECKPOINT**. At every checkpoint, stop, summarize what you built, list how to run it, and wait for the human. Don't start the next phase on your own.
2. **Run checks before every checkpoint:** `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Each must pass.
3. **Commit after each phase.** Use a message like `phase N: <summary>`.
4. **Don't pin crate versions from memory.** Add dependencies with `cargo add <crate>` so you get the current release, then read that version's docs. Several APIs here (winit, wgpu, windows-rs) change between versions.
5. **All animation must be time-based.** Use delta time and absolute song time, never frame counts. Every scene and lyric effect should look identical at 30 FPS and at 360 FPS, only smoother.
6. **Never block the render thread.** Networking, media-session polling, file decoding and image conversion all run on background tasks and communicate with the app through channels.
7. **No secrets in the repo.** A Spotify client ID, if used, comes from the config file or an environment variable.
8. **Respect data sources** (section 6). Set a descriptive `User-Agent` on every request, cache responses, back off on errors, and **don't scrape Genius lyric pages** (section 6.3 explains why).
9. **Ask before adding any heavy dependency** that isn't listed in section 3, such as a full GUI toolkit, ffmpeg bindings or a browser engine.
10. Whenever this spec is ambiguous, pick the simpler option. Write the decision down in `docs/DECISIONS.md` and keep going.

---

## 1. Product summary

Glyphwave is a lightweight desktop app written in Rust. It:

- **Detects** whatever song is playing on the computer: Spotify, Apple Music, a browser tab, any player that reports to the OS media controls. It also reads the song's playback position.
- **Fetches lyrics** from public databases, with time-synced lyrics preferred, so nothing is hosted by us.
- **Performs the lyrics** as kinetic ASCII typography spread across the screen, not as a caption bar. Words appear in chunks, key words slam onto the screen in giant ASCII letters, and lines dissolve back into the scene.
- **Draws everything in ASCII**, over animated ASCII backgrounds the user picks (at least 8 built in) or imports from their own images.
- **Stays simple to use:** play, pause, skip and a seek bar are always one click away.
- **Stays cheap to run:** a GPU-drawn character grid, a frame-rate cap the user sets, and near-zero work when nothing is happening.

### 1.1 The experience, in order

1. **App opens → Main Menu.** A full-window ASCII field reacts to the cursor (section 7.1). A small centered menu offers only **Start Listening**, **Settings** and **Quit**. A one-line status under the menu shows what is detected, e.g. `● Spotify — Song Title — Artist` or `○ Nothing playing yet — start a song anywhere`. Detection starts the moment the app opens.
2. **Start Listening → Stage.** The chosen background animates and the lyrics perform across it in sync. A slim control dock along the bottom holds: `⏮  ⏯  ⏭`, a draggable seek bar, `elapsed / total`, and the track title. Previous, play/pause, next and seek control the *actual* player app.
3. **Esc** returns to the menu. **Settings** is reachable from the menu or from a gear icon at the right end of the dock.

---

## 2. Platform and technology decisions (already made)

| Area | Decision | Why |
|---|---|---|
| Language | Rust (stable, 2021 edition or newer) | Low resource use, smooth frame pacing |
| Window/input | `winit` (use its current `ApplicationHandler` API) | Cross-platform, minimal |
| Rendering | `wgpu`: one instanced draw call that renders a grid of character cells from a glyph atlas | A terminal can't reliably reach 240–360 FPS, track the cursor pixel-smoothly, or render imported images. A GPU grid keeps the pure-ASCII look and stays fast. |
| UI | Custom, drawn in the same ASCII grid (buttons, slider, lists) | Keeps the art style consistent. No egui or iced. |
| Async | `tokio` on a background thread. Channels to the render thread. | Networking and media polling |
| Targets | Windows 10/11, macOS 13+, Linux (X11/Wayland) | **Build the backend for the developer's own OS first**, then the others |

**Not used:** terminal UI frameworks (ratatui and similar). Everything is ASCII *in a window*.

---

## 3. Dependencies (add with `cargo add`, then check docs)

Core: `winit`, `wgpu`, `bytemuck`, `pollster`, `fontdue` (or `ab_glyph`), `tokio` (rt-multi-thread, macros, time, sync), `reqwest` (rustls-tls, json), `serde`, `serde_json`, `toml`, `directories`, `tracing`, `tracing-subscriber`, `anyhow`, `thiserror`, `rand`, `rand_pcg`, `noise` (or hand-rolled simplex), `image` (png, jpeg, gif, webp), `figlet-rs`, `unicode-segmentation`, `rfd` (native file picker), `spin_sleep` (precise frame limiting).

Platform (behind `cfg(target_os = ...)`):
- **Windows:** `windows` with the `Media_Control`, `Foundation` and `Storage_Streams` features (System Media Transport Controls).
- **Linux:** `mpris` or `zbus` (MPRIS over D-Bus).
- **macOS:** `media-remote` (wraps MediaRemote and supports the Perl-adapter method needed on macOS 15.4+), or call `mediaremote-adapter` directly.

Optional (feature flags): `rspotify` (Spotify Web API backend, feature `spotify`).

Assets: one monospace font with full ASCII, box-drawing and block-element coverage, under the SIL Open Font License (e.g. JetBrains Mono or Iosevka). Put it in `assets/fonts/` with its license file. Bundle a handful of FIGlet `.flf` fonts in `assets/figlet/`, **check each font's license, and record it in `assets/figlet/LICENSES.md`**. Leave out any font whose terms are unclear.

---

## 4. Repository layout

```
glyphwave/
├─ Cargo.toml
├─ SPEC.md                    ← this file
├─ docs/DECISIONS.md          ← agent's decision log
├─ assets/
│  ├─ fonts/                  ← monospace TTF + license
│  └─ figlet/                 ← .flf fonts + LICENSES.md
└─ src/
   ├─ main.rs                 ← winit event loop, app bootstrap
   ├─ app.rs                  ← top-level state machine: Menu | Stage | Settings
   ├─ config.rs               ← Settings struct, load/save TOML
   ├─ render/
   │  ├─ grid.rs              ← Cell, Grid, layers, compositing
   │  ├─ atlas.rs             ← glyph atlas generation
   │  ├─ gpu.rs               ← wgpu setup, instanced cell pipeline
   │  ├─ shaders/cells.wgsl
   │  └─ pacing.rs            ← FPS limiter, frame timing stats
   ├─ ui/
   │  ├─ widgets.rs           ← AsciiButton, AsciiSlider, AsciiList, AsciiToggle
   │  ├─ menu.rs              ← main menu screen
   │  ├─ dock.rs              ← playback control dock
   │  └─ settings.rs          ← settings screen
   ├─ scenes/
   │  ├─ mod.rs               ← Scene trait, registry, SceneCtx
   │  ├─ menu_field.rs        ← cursor-reactive menu background
   │  ├─ ridge.rs ember.rs watcher.rs … (one file per scene)
   │  └─ imported.rs          ← user-image scene + living effects
   ├─ ascii/
   │  ├─ ramp.rs              ← luminance → character ramps
   │  ├─ convert.rs           ← image → ASCII conversion
   │  └─ figlet.rs            ← big-text rendering helpers
   ├─ media/
   │  ├─ mod.rs               ← NowPlaying trait, TrackInfo, PlaybackState
   │  ├─ clock.rs             ← SyncClock (position interpolation)
   │  ├─ mock.rs              ← fake player for testing (always compiled)
   │  ├─ windows_smtc.rs
   │  ├─ linux_mpris.rs
   │  ├─ macos_remote.rs
   │  └─ spotify_api.rs       ← feature = "spotify"
   └─ lyrics/
      ├─ mod.rs               ← LyricsProvider trait, Lyrics model, fetch pipeline
      ├─ lrc.rs               ← LRC + Enhanced-LRC parser
      ├─ cache.rs             ← on-disk cache
      ├─ lrclib.rs
      ├─ netease.rs           ← opt-in, see 6.2
      ├─ choreo.rs            ← turns lines into timed "beats" (chunks + moves)
      ├─ moves.rs             ← the animation library for lyric chunks
      └─ stage.rs             ← places, animates and retires lyric chunks on the grid
```

---

## 5. Core architecture

### 5.1 Threads and data flow

```
[render thread: winit + wgpu]  ⇄ channels ⇄  [tokio runtime thread]
   App state machine                          MediaWatcher (polls/listens to OS session)
   Scenes, Lyric Stage, UI                    LyricsFetcher (providers + cache)
   reads: SyncClock, current Lyrics           ImageImporter (decode + convert)
```

- The background side sends `AppEvent`s such as `TrackChanged(TrackInfo)`, `PlaybackChanged(PlaybackState)`, `LyricsReady(TrackId, Lyrics)`, `LyricsMissing(TrackId)` and `ImportDone(...)`.
- The render side sends `Command`s such as `PlayPause`, `Next`, `Previous`, `SeekTo(Duration)`, `FetchLyrics(TrackInfo)` and `ImportImage(PathBuf)`.

### 5.2 Grid renderer

- `Cell { glyph: u16 (atlas index), fg: [u8;4], bg: [u8;4], flags: u8 }`.
- Cell size comes from the font size setting (default ~14 px). Grid columns and rows = window size ÷ cell size, recomputed on resize.
- **Three layers**, composited each frame on the CPU into one buffer: `Background` → `Lyrics` → `UI`. A cell in a higher layer wins when its glyph isn't empty. Colors alpha-blend.
- **Readability halo:** behind every visible lyric cell, dim the background in a 1-cell radius by a configurable amount (default 60%). That way lyrics stay readable over busy scenes.
- GPU: upload the composited cell array as an instance buffer and draw instanced quads that sample the glyph atlas. One draw call per frame.
- Optional post-process shader, off by default: soft glow on bright cells, plus a faint CRT scanline toggle.
- **Glyph atlas:** rasterize the bundled font at startup with `fontdue`. Cover printable ASCII, box drawing (U+2500–257F), block elements (U+2580–259F), `·•●○◆◇★☆✦` and a few arrows. Rebuild when the font size changes.

### 5.3 Frame pacing

- Settings → **Frame rate:** `30 | 60 | 120 | 240 | 360 | Custom (10–1000)`, plus **VSync on/off**.
- With VSync on, use `PresentMode::Fifo` and cap at the lower of the chosen FPS and the monitor's refresh rate. With VSync off, use `Mailbox` or `Immediate` where supported and limit with `spin_sleep` plus winit `ControlFlow::WaitUntil`.
- Show a note in Settings when the chosen FPS is above the monitor's refresh rate: "Your display refreshes at N Hz; frames above that won't be visible."
- **Power saving:** drop to 10 FPS when the window is unfocused and nothing is playing. Stop drawing entirely when minimized. Optionally (on by default) halve the FPS when playback is paused.
- Optional FPS / frame-time overlay in the top-left (Settings toggle, plus **F3**).
- **Performance budget** (release build, 1080p, ~14 px cells ≈ 137×77 grid): ≤ 3 ms CPU per frame at 240 FPS on a mid-range laptop. Idle RAM under 150 MB. Measure this and report it at the checkpoints.

### 5.4 Scene trait

```rust
pub struct SceneCtx<'a> {
    pub t: f64,                 // seconds since scene start
    pub dt: f32,                // seconds since last frame
    pub cols: u16, pub rows: u16,
    pub cursor: Option<(f32, f32)>, // in cell coordinates, fractional
    pub cursor_velocity: (f32, f32),
    pub song_time: Option<f64>, // current playback position, if known
    pub intensity: f32,         // 0..1 "energy" (from lyric choreography; see 8.6)
    pub reduce_motion: bool,
    pub rng: &'a mut rand_pcg::Pcg32,
}
pub trait Scene {
    fn name(&self) -> &'static str;
    fn resize(&mut self, cols: u16, rows: u16);
    fn update(&mut self, ctx: &mut SceneCtx);
    fn draw(&self, layer: &mut GridLayer);
    /// Rectangles where lyrics look good on this scene (e.g. open sky). Used by the Lyric Stage.
    fn lyric_zones(&self) -> Vec<Rect> { vec![] }
}
```

---

## 6. Now-playing sync and lyrics sources

### 6.1 Detecting playback (the "sync with whatever platform" requirement)

**Default approach: read the OS media session.** It works with any player that reports to the OS and needs no account or login.

| OS | Mechanism | Gives us | Control |
|---|---|---|---|
| Windows | `GlobalSystemMediaTransportControlsSessionManager` (current session + `SessionsChanged`/`CurrentSessionChanged` events) | Title, artist, album, thumbnail, `Position` + `LastUpdatedTime`, `EndTime`, playback status | `TryTogglePlayPauseAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync`, `TryChangePlaybackPositionAsync` |
| Linux | MPRIS2 on the session D-Bus (`org.mpris.MediaPlayer2.*`) | `Metadata` (xesam:title/artist/album, mpris:length, mpris:artUrl), `Position` (must be polled), `Seeked` signal | `PlayPause`, `Next`, `Previous`, `SetPosition` |
| macOS | MediaRemote via `mediaremote-adapter` (the Perl-adapter method, which works on macOS 15.4+ without disabling SIP) | Title, artist, album, duration, elapsed, playing | Commands via the adapter |

Rules:
- Wrap each backend behind `trait NowPlaying { fn subscribe(...); async fn command(Command); }` and emit `TrackChanged` / `PlaybackChanged`.
- When several sessions exist, prefer the one that is **playing**. If more than one is playing, take the OS's "current" session. The user can pin a source in Settings (dropdown of detected apps).
- **Always ship `media/mock.rs`:** a fake player driven by a local test track (title, artist, duration, embedded LRC) with working play/pause/seek/next. Use it for all development and tests, and offer it hidden behind `--mock`.

**SyncClock (`media/clock.rs`):**
- Store `anchor_pos`, `anchor_instant`, `playing` and `rate`. `now() = anchor_pos + (Instant::now() - anchor_instant) * rate` while playing.
- Re-anchor on every position report. If the new report differs from the prediction by more than 400 ms, **snap** (that was a seek). Otherwise **ease** the difference out over ~250 ms so lyrics never visibly jump.
- Poll position about once per second as a drift correction, since some players report position coarsely.
- Apply a **global lyric offset** (Settings, ±2000 ms, default 0) plus a **per-track offset** (adjusted with `[` / `]` on the Stage, saved per track in the cache).

**Optional backend: Spotify Web API (feature `spotify`, off by default).**
- Use it only when the user turns on "Connect Spotify for more precise sync" and enters their own Client ID (Authorization Code with PKCE; scopes `user-read-playback-state user-modify-playback-state user-read-currently-playing`).
- Spotify restricted hobby-tier API access in 2026: the app owner needs Premium, user counts are capped, and the tier was renamed "Personal" in December 2026. The OS media session must therefore stay the default. **Never make Spotify required.**
- Don't use Spotify's audio-features or audio-analysis endpoints. They're restricted for new apps.

### 6.2 Lyrics providers

Fetch pipeline: `cache → LRCLIB → (NetEase, if enabled) → give up`. Stop at the first result that has **synced** lyrics. Keep a plain-text result as a fallback while continuing to look for synced ones.

**LRCLIB (primary, enabled):** free, needs no API key, and supports synced lyrics.
- `GET https://lrclib.net/api/get?track_name=…&artist_name=…&album_name=…&duration=<seconds>`. This is an exact match, tolerant to about ±2 s of duration. It returns `id, trackName, artistName, albumName, duration, instrumental, plainLyrics, syncedLyrics`, and 404 when there's no match.
- On 404, try `GET /api/search?track_name=…&artist_name=…`. Pick the best candidate by normalized title/artist similarity and closest duration. Reject it if the duration differs by more than 3 s.
- Normalize before querying: strip `(feat. …)`, `- Remastered 2011`, `(Live)`, `[Explicit]`, and similar suffixes. Retry once with the stripped title if the first query fails.
- Header: `User-Agent: Glyphwave/<version> (https://github.com/<you>/glyphwave)`.
- If `instrumental == true`, show the "instrumental" stage mode (section 8.7).

**NetEase Cloud Music (opt-in, off by default, labeled "experimental"):**
- Unofficial endpoints. Search: `https://music.163.com/api/cloudsearch/pc` (or `/api/search/get`). Lyrics: `https://music.163.com/api/song/lyric?id=<id>&lv=1&kv=1&tv=-1`, which returns `lrc.lyric` and sometimes a `tlyric` translation. Some clients also get word-level `yrc` lyrics.
- These endpoints are undocumented and can change or be blocked at any time, so isolate them in `netease.rs`, fail quietly, and never let a NetEase error surface as a crash or a scary message.
- The Settings toggle shows: "Uses unofficial NetEase endpoints. May stop working."

**Genius:** see 6.3.

**Cache (`lyrics/cache.rs`):** this is a cache, not hosting. Store fetched lyrics as JSON in the OS cache dir (`directories::ProjectDirs::cache_dir()`), keyed by a hash of normalized `artist|title|round(duration)`. Entries expire after 30 days, the cache is capped at 25 MB (evict least recently used), and "not found" results are cached for 24 h to avoid hammering the APIs.

### 6.3 About Genius (read before implementing)

The official Genius API returns song metadata and the song page URL, **not lyric text**. Getting lyrics from Genius means scraping the web page, which may violate Genius's terms. Genius also has **no timestamps**, so it can't drive synced lyrics anyway.

**Decision for v1:** don't scrape Genius. Leave a `genius.rs` stub that implements `LyricsProvider` returning `None`, with a comment that links to this section. If the human later wants it, the allowed use is metadata only, such as "View on Genius" linking to the song page.

### 6.4 Lyric data model and parsing (`lyrics/lrc.rs`)

```rust
pub struct Lyrics { pub lines: Vec<Line>, pub synced: bool, pub source: Source, pub language: Option<String> }
pub struct Line  { pub start: f64, pub end: f64, pub words: Vec<Word> }  // seconds
pub struct Word  { pub text: String, pub start: f64, pub end: f64, pub timed: bool } // timed=false → estimated
```

- Parse standard LRC `[mm:ss.xx]`, multiple timestamps per line, `[offset:±ms]`, and metadata tags. Ignore empty lines but keep them as **gaps**, which give the stage breathing room.
- Parse **Enhanced LRC** word stamps `<mm:ss.xx>` when present. That gives true word timing, with `timed = true`.
- When there are no word stamps, **estimate word timing.** Spread the line's duration across its words in proportion to `syllables(word) + 0.5`, leaving a short tail (15% of the line) held on the last word. A line's `end` is the next line's `start`, capped at `start + 8 s`.
- **Unsynced (plain) lyrics:** spread lines evenly across the track duration, flag `synced = false`, and use the calm "drift" choreography only. Show a small `unsynced` tag in the dock.
- **Unit tests are required:** multiple timestamps, offset tag, enhanced LRC, CJK text, lines with only `♪`, out-of-order timestamps, Windows line endings.

---

## 7. Screens and UI

### 7.1 Main menu

- **Background ("Field"):** a grid of characters from a soft ramp (` .·:-=+*`) driven by slow 3D simplex noise. **The cursor matters:**
  - Cells within ~12 cells of the cursor are pushed outward (displacement falls off with distance), brighten, and step up the ramp, creating a "lens" or "wake" effect.
  - Cursor velocity leaves a fading trail of disturbed characters behind it, decaying over ~1.2 s.
  - Clicking the empty background sends a ripple ring outward.
  - With no cursor input for 10 s, a slow "breathing" pulse keeps the field alive.
- **Menu:** three items, centered, each a FIGlet-rendered word in a small font (fall back to plain text if the window is narrow). Hovering highlights the item with a bracket animation, e.g. `> START LISTENING <`. Up/Down/Enter, mouse and the number keys 1/2/3 all work.
- **Status line** under the menu, updated live (see 1.1).
- If the window is very small (< 60 cols), stack the menu compactly and skip FIGlet.

### 7.2 Stage (listening screen)

- Full-window scene, the Lyric Stage on top, and the dock at the bottom.
- **Dock** (3 rows, always visible by default):
  ```
  ⏮  ⏯  ⏭   ━━━━━━━━━━━━●──────────────  1:42 / 3:58    Song Title — Artist      ⚙
  ```
  - Big click targets (each button is at least 3×3 cells). Hovering inverts colors.
  - **Seek bar:** clicking jumps, dragging scrubs, and the hover position shows a time tooltip. Send `SeekTo` on release, and preview lyric positions while dragging.
  - If a player doesn't support an action (e.g. seeking in some browser tabs), grey out that control and show a tooltip.
  - Optional "auto-hide dock after 4 s idle" (**off** by default). The dock reappears instantly when the mouse moves.
- **Keyboard:** `Space` play/pause, `←/→` seek ∓5 s, `N`/`P` next/previous, `B` next background, `Shift+B` previous background, `[`/`]` per-track lyric offset ∓100 ms, `F`/`F11` fullscreen, `Esc` menu, `F3` FPS overlay.
- **States:**
  - Nothing playing: the scene runs and a centered dim message reads *"Play a song anywhere — I'll pick it up."*
  - Fetching: a tiny spinner in the dock.
  - No lyrics found: the song title and artist perform once as big FIGlet text, then the scene runs alone with a dim line *"No lyrics found for this one."*

### 7.3 Settings

One scrollable ASCII list, grouped. Changes apply live and save to TOML immediately.

- **Display:** Frame rate (30/60/120/240/360/Custom) · VSync · Font size / cell density · Color theme (Mono Green, Amber, Ice, Ember, Full Color, plus a custom accent) · Glow · Scanlines · Show FPS
- **Background:** Scene picker with a live preview thumbnail · Motion amount (Subtle / Normal / Lively) · Import image… · Manage imported backgrounds · "Album art" scene on/off
- **Lyrics:** Style (Calm / Cinematic / Wild) · Text size bias · Readability halo strength · Global offset (ms) · Show translations (if available) · Providers: LRCLIB [on], NetEase [off, experimental], with up/down ordering
- **Playback source:** Auto (recommended) / pinned app dropdown · Connect Spotify (only if built with the feature)
- **Accessibility:** **Reduce flashing** (on by default for the first run, until the user sees the toggle explanation) · Reduce motion · High-contrast lyrics
- **About:** version, data source credits (LRCLIB, etc.), font licenses

Config file: `directories::ProjectDirs::config_dir()/glyphwave.toml`. Use serde defaults so missing keys never crash, and keep a `version` field for future migrations.

---

## 8. The Lyric Stage (the signature feature)

**Goal:** lyrics are *performed*, not captioned. Example line: *"Feel the beat through your body"*
→ `Feel the` types on softly, upper-left of the open space →
→ `BEAT` **slams** in huge FIGlet letters mid-screen with a quick bright flash and a 2-cell screen shake →
→ `through your body` flows in after it in normal-size text, curving along a gentle wave →
→ as the next line arrives, this line dissolves into drifting characters that blend into the background.

### 8.1 Pipeline

`Lyrics` → **Choreographer** (`choreo.rs`, done once per track) → `Vec<Beat>` → **Stage** (`stage.rs`, every frame) places, animates and retires them.

```rust
pub struct Beat {
    pub text: String,
    pub start: f64, pub end: f64,     // song seconds
    pub line_idx: usize,
    pub weight: Weight,               // Whisper | Normal | Hero
    pub enter: MoveKind, pub idle: IdleKind, pub exit: MoveKind,
    pub size: TextSize,               // Small | Normal | Big(figlet_font)
}
```

### 8.2 Choreographer: splitting lines into beats

1. **Score each word for emphasis:**
   - +3 for a word in the "impact" list (beat, drop, fire, burn, heart, love, feel, scream, run, fly, die, never, forever, light, dark, gone, boom, bass, alive, …). Make the list editable in config.
   - +2 for ALL CAPS in the source, or a word followed by `!`.
   - +1 for words longer than 5 letters.
   - +2 when the word is held. With timed words: duration > 0.6 s. With estimated timing: the last word of a line that has a long gap after it.
   - +1 for a word repeated within the song (chorus hooks).
   - −3 for stopwords (the, a, to, of, and, in, I, you, my, your, it, is, …).
2. **Choose at most one Hero word per line**, and only if its score ≥ 4. Also enforce a cooldown: at least ~4 s between heroes. In **Calm** style, heroes go to choruses only. In **Wild** style, the threshold is 3 and the cooldown 2 s.
3. **Chunk the rest** into groups of 1–3 words, breaking at commas, at the hero word, and wherever the gap between words is > 0.35 s. Each chunk's `start` is its first word's start, and its `end` is the line's end.
4. **Pick moves** from section 8.4 with a PRNG **seeded by the track ID**, so a song is performed the same way every time. Avoid repeating the same entrance twice in a row. Hero beats get a "big" entrance.
5. **Lookahead:** schedule entrance animations to begin **80 ms before** the word's time, so they land on the beat rather than after it.

### 8.3 Stage: placement and lifecycle

- **Free-space map:** keep an occupancy grid. Lyrics avoid the dock, other live lyric chunks (with a 1-cell margin) and, when available, the scene's `lyric_zones()`, which are preferred spots.
- **Reading order is sacred.** Chunks of the *same line* are placed left-to-right and top-to-bottom relative to each other (the next chunk goes to the right of, or below, the previous one, offset a little). That keeps a line readable as one thought even when it's scattered. A *new line* may jump anywhere in free space, favoring a different region than the last line.
- **Hero words** are centered in the largest free rectangle, rendered with a big FIGlet font sized to fit (try the fonts from largest to smallest). If none fits, fall back to double-height block letters, then to normal text drawn in bold color.
- **Lifetime:** a chunk stays at full visibility until the next line starts plus 0.3 s, and **at least 1.2 s in total** so nothing flickers by unreadably. At most 2 lines are on screen at once. The older line is always fading.
- **The current word** within a visible line gets a subtle highlight (brighter color) that moves word by word using word timing, like karaoke but understated.
- **Gaps / instrumental breaks > 4 s:** no new lyrics. Remaining text drifts away and the scene can brighten a little. Show a quiet `♪` pulse, or a countdown dot pattern `· · ·` in the last 3 s before vocals return.

### 8.4 Moves library (`moves.rs`)

Each move is a pure function of `(progress 0..1, chunk, rng)` that returns per-character positions, glyph substitutions and colors. All moves must be time-based.

**Entrances:**
- `Typewriter`: characters appear one at a time with a blinking block cursor.
- `Decode`: each character cycles through random glyphs before settling ("hacker reveal").
- `Assemble`: characters fly in from random off-screen points and ease into place.
- `Rain`: characters fall from the top of the screen into position with a small bounce.
- `Slam` (Hero): a giant FIGlet word appears at 130% size, then snaps to 100% over 80 ms, with a one-frame brightness flash (subject to Reduce flashing) and a 2-cell screen shake that decays over 200 ms.
- `Bloom` (Hero): the word grows from its center outward, ring by ring.
- `Ink`: characters fade up from dim to bright, left to right.
- `Wave`: characters rise into place along a sine wave.

**Idle** (while visible): `Still`, `Breathe` (slow brightness pulse), `Float` (±0.3-cell drift), `Shimmer` (an occasional random glyph flicker on 1–2 chars), `Jitter` (Wild style only).

**Exits:** `Dissolve` (characters turn into background-ramp glyphs and fade), `Drift` (characters rise like embers and fade), `Shatter` (characters scatter outward), `Wipe` (left-to-right erase), `Sink` (characters fall off the bottom).

**Theme pairing:** a scene can suggest preferred exits. For example, Ember Pit prefers `Drift` (lyrics burn up like embers), Night Rain prefers `Sink`, and The Watcher prefers `Dissolve`.

### 8.5 Styles

- **Calm:** Typewriter, Ink and Wave entrances; Dissolve and Drift exits; heroes rare; no shake.
- **Cinematic** (default): all moves, heroes on the strongest words, a small shake.
- **Wild:** more heroes, Jitter idle, Shatter exits, bigger shake, color shifts per line.

### 8.6 Energy signal

We don't capture audio in v1. Instead, compute `intensity` (0..1) from lyric density (words per second over the last 4 s) plus a boost for hero moments, and pass it to scenes through `SceneCtx.intensity`. Scenes react subtly: more shooting stars, taller flames, faster rain.
*Phase 11 (optional):* real audio reactivity through system loopback capture (WASAPI loopback via `cpal` on Windows, a PipeWire/PulseAudio monitor source on Linux; on macOS it requires a virtual audio device, so it may be skipped). Ask the human before starting this.

### 8.7 Special cases

- **Instrumental:** the track title appears as a big FIGlet entrance, then the scene plays with a higher intensity baseline.
- **Long lines** (> 8 words): split into two "sub-lines" at the most natural break (comma, or the middle).
- **Non-Latin scripts:** if a glyph isn't in the atlas, rasterize it on demand into an overflow atlas page. FIGlet heroes only apply to ASCII words. Non-ASCII heroes use normal text with Bloom and bold color.
- **Translations** (NetEase `tlyric`): when enabled, show them under the line in dim small text.
- **Accessibility:** with Reduce flashing on, flashes become ≤ 30% brightness changes and are limited to **at most 3 flashes per second** (WCAG 2.3.1 general flash threshold). With Reduce motion on: no shake, only Ink entrances and Dissolve exits, and scene motion at 30%.

---

## 9. Backgrounds

### 9.1 Requirements for every built-in scene

- Original procedural animation (no copying existing ASCII art or recognizable copyrighted imagery). The motion should be **subtle by default**: slow, ambient, never stealing focus from the lyrics.
- Exposes `lyric_zones()`, reacts gently to the cursor (parallax or a local effect), and scales `intensity` into its motion.
- Renders correctly at any grid size from 60×20 up to 400×120.
- Uses the active color theme (each scene defines its palette as theme-relative roles: `dim`, `mid`, `bright`, `accent`).

### 9.2 Built-in scenes (build at least 8; 10 listed so there are spares)

1. **Midnight Ridge:** three layered mountain silhouettes (fractal ridgelines from 1D noise, characters `/\^_` and fills `▓▒░`) with slow parallax that follows the cursor's horizontal position. Twinkling stars (`. · * ✦`, random phase). A **shooting star** crosses on a diagonal arc with a fading `-` / `=` trail every 6–20 s (more often with higher intensity). Lyric zone: the sky.
2. **The Watcher:** a large, centered, original eye drawn with layered ASCII (lashes, almond outline, iris ring of `@%#`, pupil `●`). **It blinks** every 4–12 s (lids close top-down over 120 ms, open over 180 ms, with a double blink 15% of the time), and **the pupil follows the cursor** (clamped inside the iris and eased). With high intensity, the iris ring slowly rotates its characters. Lyric zones: above and below the eye.
3. **Ember Pit:** a campfire built on a classic "fire" cellular automaton (heat propagates upward with random decay, mapped to ` .:*sS#$` and warm theme colors) atop a log silhouette. **Embers** (`'` `.` `*`) rise, sway and fade. Moving the cursor near the flames bends them away slightly (a wind effect). Lyric zone: above the flames.
4. **Night Rain:** a silhouetted city skyline with randomly lit windows that slowly toggle. Diagonal rain streaks (`/` `|` `'`) fall at parallax depths, splashes `.` land at street level, and occasional distant lightning (a dim sky brighten, subject to Reduce flashing). The cursor acts as an "umbrella" that deflects rain locally.
5. **Tidewater:** a moonlit sea of layered sine and noise waves (`~ ≈ -`). The moon's reflection shimmers as a column of broken `=`/`-`. Gulls (`v`) drift by every so often. The cursor nudges the swell height near it.
6. **Aurora:** curtains of northern lights (vertical columns whose brightness follows moving noise bands, `│ ║ ¦ :`) over a pine-forest silhouette (`^` stacks) and a snowy ground line. The curtains sway faster with intensity.
7. **Deep Drift:** a slow 3D starfield flowing gently toward the viewer (stars scale `.`→`·`→`*`→`✦` as they approach), with a faint noise nebula. The cursor position steers the flow's vanishing point.
8. **Lantern Pond:** a dark pond with floating lanterns (`[o]`) bobbing slowly. Moving the cursor across the water leaves **expanding ripple rings**. Fireflies (`·` blinking) wander along curl-noise paths.
9. **Desert Highway:** a road receding to a vanishing point with a horizon, dashed center lines scrolling toward the viewer, a huge moon, and heat shimmer near the horizon (row offset by noise). The cursor slightly shifts the camera.
10. **Static Bloom:** abstract warping plasma made of layered sine fields mapped to the ramp, slowly cycling hue. It's the "music visualizer" option and leans hardest into intensity.

Plus two special scenes:
- **Album Art:** the current track's cover art (from the media session thumbnail or `mpris:artUrl`) run through the image converter (9.3), with the "living" effects of 9.4. It falls back to Midnight Ridge when there's no art.
- **Imported:** any user image (9.3–9.4).

### 9.3 Image → ASCII conversion (`ascii/convert.rs`)

The user picks **Import image…** in Settings, which opens a native file dialog (`rfd`) for PNG/JPEG/WebP/GIF/BMP.

1. Decode with `image` on a background task. Store a **copy of the source image** (downscaled to a maximum of 1600 px on its long edge) plus import settings in `data_dir/backgrounds/<uuid>/`. Store the source, not frozen ASCII, so the image re-converts perfectly at any window size or font size.
2. Convert to the current grid:
   - Resize to `cols × rows`, correcting for the cell aspect ratio (cells are ~2:1 tall, so sample 2 source rows per character row).
   - Compute luminance (Rec. 709) and apply adjustable **brightness, contrast and gamma**.
   - Map to a character **ramp** (choice of: Classic ` .:-=+*#%@`, Dense 70-char, Blocks ` ░▒▓█`, Minimal ` .·•●`), with an **invert** option for light images.
   - **Edge mode** (optional): run a Sobel filter, and where edge strength is high, use directional characters (`| / - \`) following the gradient angle. This makes outlines crisp.
   - **Dithering** (optional): Floyd–Steinberg on luminance before ramp mapping.
   - **Color modes:** theme monochrome, or per-cell original color (average of the source block), with a saturation slider.
3. A preview panel in Settings shows the result live as the sliders change. **Save** adds it to the background list.
4. Conversion of a 200×100 grid must take under 30 ms, so resizing the window stays smooth. Cache the converted grid until size or settings change.

### 9.4 Animating imported images (explore all of these, ship what works well)

Imported images are static by default. Offer these toggleable **"living" effects**, each with an amount slider. All are cheap, procedural, and layered on top of the converted grid:

- **Animated GIF / animated WebP:** decode every frame (`image`'s `AnimationDecoder`), convert each frame to ASCII at the current grid size (cached), and play back at the file's frame timing. *This is real animation for user uploads. Build it first in this section.*
- **Shimmer:** in low-contrast regions, characters occasionally swap to a neighbor on the ramp, driven by slow noise. The image looks alive without changing.
- **Breathing light:** a slow global brightness or contrast oscillation (±5%).
- **Depth parallax:** treat luminance (or a blurred luminance) as a fake depth map. As the cursor moves, offset brighter (nearer) regions more than darker ones by up to 1–2 cells. This gives a cheap 2.5D tilt.
- **Sky detection + weather overlays:** estimate the "sky" as the connected low-detail region touching the top edge (low Sobel energy). Overlay one of Stars twinkling / Shooting stars / Snow / Rain / Drifting clouds / Fireflies in that region only.
- **Highlight sparkle:** the brightest 1% of cells occasionally sparkle (`✦` flash, subject to Reduce flashing).
- **Wind sway:** a sinusoidal horizontal offset that increases toward the top of detected "soft" regions (high-frequency texture, such as foliage). Experimental.
- **Glitch pulse:** rare row-shift glitches synced to hero lyric moments.

Short video files (MP4/WebM) are **out of scope for v1** because they'd need ffmpeg. Note it in `DECISIONS.md` as a possible future feature.

---

## 10. Build plan: phases, in order

> Each phase lists **tasks**, **acceptance criteria** and a **CHECKPOINT**. Stop at every checkpoint.

### Phase 0: Project scaffold
- `cargo new glyphwave`, set up the module tree from section 4 (empty modules with `todo!`-free stubs that compile), `tracing` logging, `anyhow` error handling, `config.rs` with defaults plus TOML load/save, and `docs/DECISIONS.md`.
- Add CI (GitHub Actions): fmt, clippy (`-D warnings`) and tests on Windows, macOS and Linux.
- **Accept:** `cargo run` opens an empty, resizable, black window titled "Glyphwave" that closes cleanly. CI config exists.
- **CHECKPOINT 0.**

### Phase 1: ASCII grid renderer and frame pacing
- Glyph atlas from the bundled font, the wgpu instanced cell pipeline, the three-layer grid with compositing, and resize handling.
- Frame limiter with the FPS setting (temporarily switchable by keys 1–6 for 30/60/120/240/360/uncapped), VSync toggle (`V`), and the F3 overlay showing FPS, frame time and grid size.
- A test pattern: scrolling ramp gradients plus the full glyph set.
- **Accept:** text is crisp at all sizes; resizing never crashes or stretches glyphs; the measured FPS matches the cap within ±5% where the display allows it; animation speed is identical at 30 and 240 FPS; CPU and RAM numbers are reported.
- **CHECKPOINT 1.** Show screenshots or a description, plus the numbers.

### Phase 2: Scene system and main menu
- `Scene` trait plus registry, `menu_field.rs` (section 7.1, with full cursor reactivity), the ASCII widgets (button, list), and the menu screen with Start Listening / Settings / Quit (Settings can be an empty placeholder screen for now). Quit exits.
- The app state machine: Menu ↔ Stage (empty) ↔ Settings, with Esc going back.
- **Accept:** the menu field visibly reacts to cursor movement, trails and clicks; navigation works by mouse, arrows and number keys.
- **CHECKPOINT 2.**

### Phase 3: Now-playing (mock + first real backend)
- `NowPlaying` trait, `SyncClock` (with unit tests: snap, ease, pause, rate), and the **mock player** behind `--mock`.
- **The real backend for the developer's OS** (whichever OS you're building on), wired to the menu status line.
- **Accept:** starting, pausing, skipping and seeking a song in a real player updates the status line within 1 s; the clock stays within ±150 ms of the player over a 3-minute song (log the measured drift).
- **CHECKPOINT 3.**

### Phase 4: Stage screen and control dock
- The dock from section 7.2: buttons, seek bar with drag/scrub, time display, title, gear icon, and keyboard shortcuts. Commands go to the real player. Unsupported actions are greyed out.
- A placeholder scene behind the dock (reuse the menu field at low intensity).
- **Accept:** every control works against the real player and the mock; nothing in the dock is more than one click away.
- **CHECKPOINT 4.**

### Phase 5: Lyrics fetching, parsing and timing
- `lrc.rs` with full tests (section 6.4), `lrclib.rs` (get → search fallback, normalization), the cache, and the fetch pipeline triggered on `TrackChanged`.
- **Temporary debug view:** on the Stage, draw the current line plainly at the center, with the current word highlighted, to verify sync before any fancy rendering.
- **Accept:** synced lyrics are found for at least 8 of 10 popular test songs; the highlighted word stays in sync by ear; the per-track offset keys work and persist; nothing hangs when offline (a graceful "No lyrics" state).
- **CHECKPOINT 5.**

### Phase 6: Lyric Stage v1 (kinetic typography)
- `choreo.rs` (scoring, hero selection, chunking, seeded move selection, lookahead) with unit tests on sample lines. Include the "Feel the beat through your body" example and assert that `beat` becomes the hero with the chunks `["Feel the", "BEAT", "through your body"]`.
- `stage.rs` (occupancy map, reading-order placement, lifetimes, max 2 lines, current-word highlight, readability halo).
- `moves.rs` with **at least** Typewriter, Decode, Slam, Ink, Wave, Dissolve and Drift. FIGlet hero rendering with size fallback.
- Styles (Calm / Cinematic / Wild), Reduce flashing and Reduce motion.
- **Accept:** a full song plays with lyrics performed around the screen, readable at all times, no overlaps, heroes landing on the beat; switching styles visibly changes the feel; Reduce flashing works.
- **CHECKPOINT 6.** *This is the most important checkpoint, so expect tuning feedback from the human.*

### Phase 7: Built-in backgrounds
- Implement at least 8 scenes from section 9.2 (Midnight Ridge, The Watcher and Ember Pit are required, plus 5 others), each with lyric zones, cursor reaction and intensity response. Add `B` / `Shift+B` cycling.
- Add the remaining moves (Assemble, Rain, Bloom, Shatter, Wipe, Sink) and scene-preferred exits.
- **Accept:** every scene runs within the performance budget at 240 FPS, looks good at small and large grid sizes, and keeps lyrics readable.
- **CHECKPOINT 7.**

### Phase 8: Settings screen
- The full section 7.3 settings UI, built with ASCII widgets: live apply, persistence, scene picker with live preview, FPS options including Custom, and the about/credits page.
- **Accept:** every setting persists across restarts; a corrupted or old config file falls back to defaults without crashing.
- **CHECKPOINT 8.**

### Phase 9: Image import and living backgrounds
- Import flow, the converter (9.3) with live preview and sliders, animated GIF/WebP support, the living effects from 9.4 (at least Shimmer, Breathing, Depth parallax and Sky weather overlays), and the Album Art scene.
- **Accept:** importing a photo produces a recognizable ASCII background in under 1 s; an animated GIF plays smoothly; the effects are toggleable and cheap (within budget).
- **CHECKPOINT 9.**

### Phase 10: Remaining platforms and optional sources
- The other two OS media backends, the NetEase provider (opt-in), the Spotify backend behind its feature flag, and the source-pinning dropdown.
- **Accept:** detection, controls and sync work on all three OSes (the human may need to test on hardware you can't access, so provide a test checklist).
- **CHECKPOINT 10.**

### Phase 11: Polish and packaging
- Performance pass (profile; avoid per-frame allocations; reuse buffers), the first-run experience (brief Reduce-flashing notice, hint text), app icon, and release builds with an installer or bundle per OS (`cargo-dist` or `cargo-bundle`). A README with screenshots and data source credits.
- *Optional, ask first:* audio-reactive mode (section 8.6).
- **CHECKPOINT 11. v1.0.**

---

## 11. Testing requirements

- **Unit:** LRC parsing, word-timing estimation, SyncClock, the choreographer (deterministic output for a fixed seed), title normalization, the cache key and expiry, and the image converter (a known small image produces a known ASCII output).
- **Integration:** the mock player plus embedded LRC drives the Stage headlessly for 60 simulated seconds at 30 and 240 FPS, and the set of visible lyric chunks at each timestamp must match between the two runs (this proves time-based animation).
- **Network tests** against LRCLIB live behind `#[ignore]` so CI doesn't hit the API.
- **Manual test checklist** in `docs/TESTING.md`: per-OS detection with Spotify desktop, a browser tab (YouTube or YouTube Music), and Apple Music on macOS; seek/skip; offline mode; resize; fullscreen; multi-monitor.

## 12. Definition of done (v1)

- Opens to the cursor-reactive menu with Start Listening / Settings / Quit and auto-detects playing music.
- Play, pause, previous, next and seek work from a dock that's always reachable.
- Synced lyrics from LRCLIB (NetEase optional) are performed as kinetic ASCII typography with hero words, in sync, readable, and in three styles.
- At least 8 original animated ASCII backgrounds, plus user image import with live conversion, animated GIF support and "living" effects.
- FPS setting: 30 / 60 / 120 / 240 / 360 / Custom, plus VSync; meets the performance budget.
- Accessibility toggles work, and no Genius scraping.
