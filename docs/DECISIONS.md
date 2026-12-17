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
