# Glyphwave · Checkpoint 2

Run `cargo run --release` in the project folder or open the Windows executable. The app starts on the main menu. To revisit the renderer test, run `cargo run --release -- --pattern`.

![Glyphwave menu](menu.png)

## Try the menu

- Move the pointer through the field. The characters spread outward and brighten. Fast movement leaves a fading trail for up to 1.2 seconds. Click outside the buttons for an expanding ring. Leave the pointer still for ten seconds to see a slow brightness pulse.
- Use the mouse, Up and Down with Enter, or 1 for Start Listening, 2 for Settings and 3 for Quit. Quit closes the app immediately.
- On Stage, use S or click Settings. Esc and the Back control return to the previous screen. Stage and Settings are placeholders. The status line stays at “Nothing playing yet” until the media backend is added.
- F3 toggles statistics, V toggles VSync and the minus and plus keys adjust font size. Hold Shift with 1 through 6 to change the FPS limit from the menu.

[Click ripple and mouse trail](field.png) · [Compact layout](menu-compact.png) · [1080p with statistics](menu-full.png)

## Validation

Windows x64 release build on a GeForce RTX 4090 and 360 Hz display, with the wgpu OpenGL backend. The 1920 × 1080 client area held 240 × 67 cells. F3 was on, VSync off and the cap was 240 FPS. The harness sent window input and focus events directly to Glyphwave.

| Measurement | Result |
| --- | ---: |
| Mean focused frame rate over six one-second samples | 235.79 FPS |
| Sample range | 214.76–240.10 FPS |
| Estimated process CPU time per frame | 2.05 ms |
| Unfocused frame rate | 10.00 FPS |
| Unfocused working set | 73.95 MB |

Five samples were within 0.1 FPS of the cap. One fell below the 5% tolerance. The mean was within 2% of the target. The CPU estimate divides 2,468.75 ms of process CPU time by the estimated number of frames over 5.117 seconds. These measurements apply to this desktop. A mid-range laptop was not tested.

The Windows checks covered mouse selection, keyboard shortcuts, returning from Settings to either screen, resizing to 448 × 320, and clean exit. All 15 local tests passed along with rustfmt and Clippy with warnings denied. Automated tests cover the idle delay, trail expiry, pointer movement between redraws, ripple expansion, and matching animation at shared timestamps at 30 and 240 FPS. Hosted CI was not run.
