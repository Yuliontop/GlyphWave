<img src="assets/glyphwave.png" width="80" alt="GlyphWave waveform icon">

# GlyphWave 1.0.1

GlyphWave turns the song playing on your computer into an animated ASCII scene. Lyrics scroll into place with the music. Words light up from the provider’s timestamps when available, or gradually across the line when only line timing is available.

![Cinematic lyrics over Midnight Ridge](docs/screenshots/lyrics.png)

## Start listening

1. On Windows, run the MSI for a per-user installation or extract the portable ZIP and open **GlyphWave.exe**. On Linux, launch **glyphwave** from the extracted bundle or install the Debian package built by the packaging workflow. On macOS, open **GlyphWave.app** from the macOS bundle.
2. Start music in your player or browser, then select **Start Listening**. Use **Settings → Playback** to pin a player if multiple apps are active.
3. Choose **Calm**, **Cinematic** or **Wild**. Reduce flashing starts on. **Settings → Accessibility** also offers reduced motion and high contrast.
4. In **Settings → Background**, pick a scene, enable album art or import a PNG, JPEG, WebP, BMP or animated GIF. Adjust the effects in the live preview. Reduce flashing or Reduce motion holds GIF and WebP animations on their first frame in both the preview and listening screen.

**Manage images** keeps archived copies on disk. Select an image, press Delete and confirm to archive it. Press T to open the archive, including copies removed by version 1.0.0. Press R to restore a copy or Delete and confirm to permanently delete that app copy. Original files are never part of the deletion.

Version 1.0.1 separates recordings such as studio and live versions in the lyric cache. You may need to fetch lyrics again and reapply per-song timing adjustments with [ and ]. Global timing settings are preserved.

![First launch with the Reduce flashing hint](docs/screenshots/menu.png)

| On the listening screen | Action |
| --- | --- |
| Space | Play or pause |
| P / N | Previous or next |
| ← / → | Seek five seconds when supported |
| B / Shift+B | Cycle backgrounds forward or backward |
| C | Change lyric style |
| S | Open settings |
| F or F11 | Toggle fullscreen |
| Esc | Go back |

![Display settings with the live scene preview](docs/screenshots/settings.png)

## Playback and privacy

GlyphWave reads media sessions through Windows SMTC, Linux MPRIS or the macOS [MediaRemote adapter](https://github.com/ungive/mediaremote-adapter). On macOS a pin waits when another app becomes the system player. Controls depend on what the player exposes. The app does not record audio.

[LRCLIB](https://lrclib.net/) supplies lyrics using song metadata. Optional [NetEase Cloud Music](https://music.163.com/) lookups use unofficial endpoints and send artist and title. Leave LRCLIB first to use NetEase only for missing or untimed results. If LRCLIB is temporarily unavailable, GlyphWave can read cached backup lyrics and retries without sending a new NetEase query. Lyrics are cached locally. Remote artwork can be downloaded from a URL supplied by the player. Use `--offline` to disable these requests.

The optional [Spotify Web API](https://developer.spotify.com/documentation/web-api) build can follow playback on other devices. See the [connection instructions and platform checklist](docs/TESTING.md). Local Spotify Desktop playback works through system media sessions without the Web API feature.

Settings live in the per-user configuration directory in `glyphwave.toml`. Pass `--config path/to/profile.toml` for a separate profile. Try `--mock` to explore the silent demo tracks shown here.

## Build and package

Use stable Rust with the native build tools for your platform. Windows builds need the MSVC toolchain and Windows SDK.

```sh
cargo test --locked
cargo run --release --locked -- --mock
cargo build --release --locked
cargo build --release --locked --features spotify
```

The last command replaces the standard executable in the release directory. Build the standard version again before packaging a default release.

- **Windows x64** — Run `./packaging/windows.ps1 -Wix path/to/wix3/bin` in PowerShell with WiX 3.14.1. The MSI and ZIP appear under `target/bundle`.
- **Linux and macOS** — Install [cargo-bundle](https://github.com/burtonageo/cargo-bundle) with `cargo install cargo-bundle --locked`. Run `cargo bundle --release --format deb` on Linux or `cargo bundle --release --format osx` on macOS.
- **Linux x64 portable bundle** — With Python 3.11 or later, run `python packaging/linux.py target/release/glyphwave target/bundle` on the Linux release binary. The script also accepts a cross-compiled binary path.
- [Package workflow](.github/workflows/package.yml) runs on manual dispatch or a version tag. It uploads build artifacts for review. Windows packages are unsigned and the macOS app is ad hoc signed. Public distribution signing and notarization require separate credentials.

## Credits

[JetBrains Mono](https://www.jetbrains.com/lp/mono/) is distributed under the [SIL Open Font License](assets/fonts/OFL.txt). The [banner alphabets](assets/figlet/LICENSES.md), demo tracks’ lyric fixtures and artwork are original project assets. Lyrics and cover art supplied by external services belong to their respective rights holders.
