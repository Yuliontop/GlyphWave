# Glyphwave · Checkpoint 1

The renderer opens directly on a moving character test pattern. The menu and playback features belong to later phases.

## Run

From the project directory with Rust stable installed, run `cargo run --release`. The first launch creates `glyphwave.toml` in the OS configuration directory reported in the log.

| Key | Effect for this session |
| --- | --- |
| 1 / 2 / 3 / 4 / 5 | 30 / 60 / 120 / 240 / 360 FPS |
| 6 | Remove the software cap. VSync can still limit presentation. |
| V | Switch between FIFO and the fastest supported unsynchronized mode |
| F3 | Toggle average FPS, frame interval and grid dimensions, plus one-second log samples |
| − / + | Rebuild the atlas at a smaller or larger size, from 8 to 64 px |

![Renderer with F3 enabled at 1200 by 720](preview.png)

[Full HD capture](full.png) · [Compact capture after a font change and resize](compact.png)

## Release measurements

Windows x64, GeForce RTX 4090, wgpu OpenGL, 360 Hz display, 1920 × 1080 client area. JetBrains Mono at 14 px gives 8 × 16 physical pixel cells and a 240 × 67 grid. This is a desktop result. The mid-range laptop budget needs a separate hardware check.

The table gives arithmetic means of one-second samples of successfully presented frames. The test sent key and focus events to the Glyphwave window. F3 was enabled throughout measurement. Frame submissions above the display rate do not imply that every frame was visible.

| Setting | VSync | Mean FPS | Sample range | Samples |
| --- | --- | ---: | ---: | ---: |
| 30 | Off | 29.99 | 29.98–30.01 | 3 |
| 60 | Off | 59.99 | 59.94–60.04 | 3 |
| 120 | Off | 120.00 | 119.94–120.12 | 3 |
| 240 | Off | 240.02 | 239.79–240.30 | 6 |
| 360 | Off | 354.95 | 344.93–359.97 | 3 |
| Uncapped | Off | 663.88 | 586.61–737.76 | 3 |
| Uncapped | On | 344.97 | 337.33–352.41 | 3 |
| Unfocused at 240 | Off | 10.00 | 9.99–10.01 | 2 |

- **CPU at 240 FPS** averaged approximately 1.32 ms per frame. Windows reported 1,593.75 ms of total process CPU time over 5.016 seconds, or about 1,204 frames. The 4.17 ms shown on screen is the mean interval between frames.
- **Working set** was 73.3 MB both at 240 FPS and while unfocused. Minimized, the process accrued no measurable CPU time over 2.2 seconds.
- **Resize** was exercised through small, odd-sized and full HD client areas, plus minimize, restore, font changes and clean close. The glyph chart collapses to a single wrapped strip on narrow windows and hides when there is too little height.
- **Animation** matched cell for cell at every shared timestamp during one simulated second at 30 and 240 FPS.
- **Checks** passed locally on Windows with `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` (8 tests). The CI matrix is configured for Windows, macOS and Linux. No hosted CI run was performed.

## Phase 0 baseline

Commit `4e43edc` opened a resizable black window named Glyphwave. All pixels were black after a resize to 820 × 512 and the process exited with code 0. This static build used a 216 MB working set and drew only on demand. Its formatting, lint and configuration checks passed.
