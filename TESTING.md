# Solfall 0.0.1b · Workshop Yard

Local Windows x64 prototype. Rust 1.101.0 with the MSVC toolchain, Windows SDK and Bevy 0.16.1. The dependency resolution is pinned in Cargo.lock. The 60 Hz character step is independent of rendering.

## Build from the repository

Use PowerShell from the project root with Rust and the Visual Studio C++ build tools installed. The first command adds Cargo to this shell only. Install the standard rustfmt and Clippy components with `rustup component add rustfmt clippy` if missing. The initial build downloads dependencies.

```powershell
$env:Path = "$HOME\.cargo\bin;" + $env:Path
cargo fmt --check
cargo clippy --locked --profile prototype --all-targets --no-deps -- -D warnings
cargo test --locked --profile prototype
cargo build --locked --profile prototype
.\target\prototype\solfall.exe
```

Copy the executable to any local testing directory. No separate assets are needed. The optional `--review` flag opens an invisible window, writes four PNG files in the working directory and exits. Use an empty writable directory. It never captures the pointer.

## Controls and short route

- WASD to walk, Shift to sprint, mouse to look, Space to jump. R returns to the start. F3 shows the last lane time and movement state.
- Pan slowly past the wall lettering. Use F4 to compare smooth look (default, 8 ms time constant) with raw look at the same sensitivity. In F3, Peak is the longest frame in the last sample window. X moves counts frames with horizontal mouse movement out of all frames in that second.
- Walk forward across both amber stripes. F3 should show 2.00 seconds between them. Reset, then hold sprint until you cross both stripes. The same 10 m should take 1.25 seconds. Turn left and explore the doorway, machine aisle, blocks and narrow gap.
- Press Escape to release the mouse, adjust vertical field of view and sensitivity, resume or quit. Release movement keys before resuming. Settings last one session.

## Unattended video test

Install FFmpeg with ffprobe on the test PC and make both available on PATH. Run one of these commands in PowerShell from the project root.

```powershell
# Installed desktop build
.\tools\record-playtest.ps1
# Fresh build from the checkout
.\tools\record-playtest.ps1 -Exe .\target\prototype\solfall.exe
```

The script starts the game in a hidden window. It drives the player through two takes using the regular movement, collision and look code. The route times a sprint, jumps a hurdle, passes through the doorway and turns to inspect both machines. Bevy captures the game render directly. The script never uses desktop recording, the microphone or physical input.

Each run gets a new folder in `captures`. Check `report.txt` and `Solfall-playtest.mp4`. The script checks the route, 450 numbered frames and a silent 15-second H.264 video at 30 fps. Use `-KeepFrames` to keep the original images after a successful encode. Failures leave the available files in place. Each stage (game, encode and video check) times out after ten minutes by default. PLAYTEST PASS covers the route. Check for VIDEO PASS as well before sharing. Give each concurrent review its own working directory.

The recorder keeps results local. To share a clip, review it first and attach just the MP4 to a prerelease in the private Solfall repository. Keep captures out of source control.

## Verification

All 16 automated checks passed for 0.0.1b. Formatting and Clippy passed. The checks cover movement, the actual yard colliders including stops at both door posts and the hurdle, timing at simulated 30, 60 and 144 FPS, mouse travel across different frame rates, uneven mouse reports at 160 FPS, menu input and the recorded route. The recorded sprint took 1.250 seconds and the jump peaked at 0.900 m. The player cleared the hurdle and doorway and completed both turns. The extracted ZIP produced four review images while the matching Windows build captured 450 video frames. The desktop and extracted executables had identical hashes.

The scripted route uses fixed time steps. It cannot measure physical mouse feel, live frame pacing, native Alt+Tab or performance on other hardware. The [test card](planning/prototype-0.0.1.md) tracks hands-on checks. Graphics remain low with baked shadows and no MSAA.

The current goal is scale and movement. Objects do not yet move or accept items. There is no audio, construction, inventory, save or production system in this build.
