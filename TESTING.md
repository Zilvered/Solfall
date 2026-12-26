# Solfall 0.0.1 · Workshop Yard

Local Windows x64 prototype. Rust 1.101.0 with the MSVC toolchain, Windows SDK and Bevy 0.16.1. The dependency resolution is pinned in Cargo.lock. The 60 Hz character step is independent of rendering.

## Build from the repository

Use PowerShell from the project root with Rust and the Visual Studio C++ build tools installed. The first command adds Cargo to this shell only. The initial build downloads dependencies.

```powershell
$env:Path = "$HOME\.cargo\bin;" + $env:Path
cargo fmt --check
cargo test --locked --profile prototype
cargo build --locked --profile prototype
.\target\prototype\solfall.exe
```

Copy the executable to any local testing directory. No separate assets are needed. The optional `--review` flag opens an invisible window, writes four PNG files in the working directory and exits. Use an empty writable directory. It never captures the pointer.

## Controls and short route

- WASD to walk, Shift to sprint, mouse to look, Space to jump. R returns to the start. F3 shows the last lane time and movement state.
- Walk forward across the two amber stripes. Expect 2.00 seconds. Reset and sprint for 1.25 seconds. Turn left and explore the doorway, machine aisle, blocks and narrow gap.
- Press Escape to release the mouse, adjust vertical field of view and sensitivity, resume or quit. Release movement keys before resuming. Settings last one session.

## Verification

Twelve automated checks passed on the development PC. The suite exercises movement, doorway and wall collisions, the real yard obstacles, lane timing at simulated 30, 60 and 144 FPS, and a windowless Bevy input and menu harness. Formatting passed. Two separate copies of the final executable, including the extracted ZIP, exited successfully in hidden visual review mode. Verified the matching executable hashes. Reviewed the lane, boiler gauge, machinery and resized pause panel. This is a static low-poly scene with baked colors and floor shadows. MSAA, dynamic shadows and extra effects are off.

Local Vulkan loader diagnostics mention existing third-party overlay entries and an unrecognized presentation mode. Both review runs rendered normally. No system overlay settings were changed. Automated tests cannot certify a physical mouse, Alt+Tab behavior, camera comfort or frame rates on the target PC. See the [test card](planning/prototype-0.0.1.md) for the remaining walk-through.

The current goal is scale and movement. Objects do not yet move or accept items. There is no audio, construction, inventory, save or production system in this build.
