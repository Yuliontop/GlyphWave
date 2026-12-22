# Phase 10 playback checks

Use the regular build for system playback. No Spotify sign-in is needed to follow Spotify Desktop through the OS. Choose **Settings → Playback → Playback source → Auto**, then **Start Listening**.

## Hardware checklist

Repeat the steps below for each player. Record OS version, player version, disabled controls, timing drift and any permission prompt.

| OS | Players to check | Expected source behavior |
| --- | --- | --- |
| Windows | Spotify Desktop, YouTube or YouTube Music in a browser | Auto follows Windows media sessions. Pin the browser, then start Spotify. The browser stays selected. |
| Linux | Spotify Desktop, YouTube or YouTube Music in a browser | Use a desktop session with a session bus and [MPRIS](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) enabled. Auto favors playing sessions and keeps the current one on ties. |
| macOS | Apple Music, Spotify Desktop, YouTube or YouTube Music in a browser | Play each app once so it appears in the list. The [MediaRemote adapter](https://github.com/ungive/mediaremote-adapter) exposes the current Now Playing app. If another app takes over, a pinned source waits until it becomes current again. |

- [ ] Play a track with known synced lyrics. Check title, artist, duration, artwork and elapsed time against the player. Watch a verse and chorus for accumulating drift.
- [ ] Pause and resume from both the dock and the player. Verify time and lyrics freeze and resume together.
- [ ] Seek backward several minutes, then forward near the end. Repeat from the player and while paused. Check for a flash of 0:00, stale lyrics or a jump back. Try a live stream and verify unavailable seeking is disabled.
- [ ] Use previous and next where supported. Check that a track change clears old lyrics and artwork. Repeat with a track lacking artwork.
- [ ] Pin one app, switch players, close the pinned app and reopen Glyphwave. Verify the idle pin persists and controls never affect an unrelated player. Return to Auto.
- [ ] Resize to a narrow window, enter and leave fullscreen, then move between monitors with different scaling. Check the dock, source list, lyric positioning and settings.
- [ ] Run with `--offline`. Check native sessions, cached lyrics and local images. Remote cover downloads, online lyric lookups and Spotify sign-in should stay off.
- [ ] In **Settings → Lyrics**, enable **NetEase (experimental)** with LRCLIB first. Use an uncached song with missing or untimed lyrics. Confirm timed fallback if available. Turn it off and retry with a different uncached song. The unofficial service receives artist and title when queried.

## Optional Spotify Web API

1. Use the Spotify-enabled executable or run `cargo run --locked --features spotify`. Use a Spotify developer app you control. Register the [loopback redirect URI](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri) exactly as `http://127.0.0.1:43829/callback`.
2. Set Playback source to Auto. In **Spotify client ID**, enter your 32-character hexadecimal client ID and press Enter. Alternatively set `GLYPHWAVE_SPOTIFY_CLIENT_ID` with the saved field blank. Never enter a client secret.
3. Select **Connect Spotify** and approve the [PKCE sign-in](https://developer.spotify.com/documentation/web-api/tutorials/code-pkce-flow) in your browser. Requested scopes are `user-read-playback-state`, `user-read-currently-playing` and `user-modify-playback-state`. The ID can be saved. Tokens stay in memory for this session.
4. Play music on another Spotify device. Check position, artwork, lyrics, seek, pause and skip. Test disconnect and confirm native detection resumes. Try pinning a native app during a connection. Verify a restart requires a new sign-in.
5. Cancel sign-in and test an unavailable device. Confirm native playback remains usable. Check that `--offline` and `--mock` block sign-in.

## Verification scope

Windows checks covered the source picker with a real browser session, saving a pin, switching back to Auto, invalid ID input and offline sign-in blocking in an isolated profile. Automated tests cover callback state and path validation, playback progress and restrictions. Two live lyric service tests are ignored by default.

Linux x86-64 and Apple Silicon macOS passed cross-target Clippy checks with all features. Native execution and live Spotify account playback remain hardware and account checks. The boxes above are manual acceptance steps.

The Windows release build ran at 236.7–240.1 FPS in a short 1920×1080 silent mock test with Wild lyrics, album art, a 240 FPS cap and VSync off. Process CPU time averaged about 1.33 ms per frame over 5.1 seconds. Paused and unfocused, it dropped to 10 FPS with an 83.1 MB working set. These measurements are local to the test machine.

## Phase 11 release checks

On Windows, open a fresh profile with `--mock --config first-run.toml`. Confirm the menu says Reduce flashing ON. Choose Start Listening, open Settings, then return to the menu. The welcome message should be gone and the setting should remain on. Relaunch with the same profile to verify persistence. An existing profile with reduced flashing disabled must keep that choice.

The Windows release was exercised with silent mock playback and isolated settings. The first menu, lyrics, settings page and return to the menu were captured. The version resource reports 1.0.0. The MSI and ZIP were unpacked and their executable hashes compared to the standard build. Installation, upgrade and removal still need a clean Windows profile. Verify the Start menu shortcut, app icon, launch and retention of user settings after removal.

With the same 1080p Wild album art workload used in Phase 10, a 5.11 second sample used 1,484 ms of process CPU time. At approximately 237 frames per second this is about 1.23 ms of CPU time per frame. Idle working set was 81.5 MB with playback paused and focus lost. Measurements include scheduling noise. The headless carousel test compares every matching frame at 30 and 240 FPS over 60 seconds of mock lyrics.

On Linux, unpack the tarball and launch `./glyphwave --mock` from its directory. On a Mac, build the app bundle using the README and launch from Finder. Check icons, fonts, native file dialogs, first launch and the playback matrix above.

## 1.0.1 regression checks

Run `cargo test --locked --all-features qa_regression` on Windows. The original eight audit cases are in the source tree. The pin case now checks the separate selection channel, and the settings case passes the pre-edit snapshots to the merge operation. Two additional tests cover stale controls behind a source change and a burst of saves while the profile is locked. The original external patch was for 1.0.0 and should not be reapplied.

- Windows x64 passed 98 default tests and 102 with Spotify enabled. Both runs skipped the same two live provider tests. All ten focused checks passed. The temporary HTTP server uses loopback only.
- The extracted standard ZIP launched with silent, offline playback and a private profile. A demo animation stayed on the first frame with Reduce flashing enabled. The image was saved, archived, restored, archived again and permanently removed from that gallery. Playback and seeking were exercised with the embedded track.
- Linux x64 and Apple Silicon macOS passed all-feature cross-target Clippy checks. Live account and native device checks remain manual. On macOS test a player that ignores a seek and confirm the timeline returns to the last confirmed playback position. On Spotify test a control during a delayed poll. Check cover recovery after a network drop on Linux and Spotify.
- To check provider recovery, start an uncached song with LRCLIB first and NetEase enabled while disconnected. Check the retry message, reconnect without skipping, and verify that the current song is retried. Explicit offline mode must generate no requests. The 1.0.1 cache identity distinguishes recording versions, so older lyric cache entries may require a fresh lookup.
