# Decisions

## Phase 0

- Use stable Rust and the generated 2024 edition. Add dependencies when their phase needs them. The empty modules reserve the layout in SPEC.md.
- Use the same wgpu surface for the initial black window and the later grid. Wait for events while static.
- Create a versioned file with display defaults on first launch. Preserve unreadable or incompatible files and use defaults in memory. Other settings will join their corresponding features.
- Keep video import outside v1. Revisit codec dependencies if video becomes a requirement.
