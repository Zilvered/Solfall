# Solfall

**Workshop Yard 0.0.1c** · First-person industrial game · Rust 2024 and Bevy 0.16.1 · Windows x64

The playable prototype is a 24 × 16 m yard for testing movement, mouse look, collisions and machine scale. Walk the timing lane, clear a hurdle and inspect the boiler and crusher. Both machines are static. Building, production, saves and the campaign are future work.

The long-term goal is to grow a riverside steam workshop into an industrial network across the solar system, then escape before the Sun fails.

## Run the game

On the development PC, open `Current Version/Solfall.exe` from the desktop project. To build from a checkout with Rust and the MSVC build tools installed, run this in the project root.

```powershell
cargo run --locked --profile prototype
```

Use WASD to walk, Shift to sprint, Space to jump and the mouse to look around. R resets the route and Escape opens the pause menu. Press F3 for diagnostics, F4 to switch between smooth and raw mouse input, or hold F5 for a constant-speed turn independent of the mouse.

Start empty-handed with `cargo run --locked --profile prototype -- --valley=0`. Choose 0, 1 or 2 for different ore locations on the same 1 km² terrain. Aim at a fallen branch, loose stone or tall grass. Use E to gather, hold it to repeat, or use G for a batch. Open the pack with Tab and select a hand tool by clicking it or pressing 1 or 2. A pick can mine 192 units. Eat berries or roots with C. R returns to the terrace with your inventory. The field trial currently lasts until you close the game.

For the live opening check, run `node tools/mcp/gather.mjs` with the [development client](tools/mcp/README.md). The test drives a fresh player from an empty pack to a stone pick and a 64-unit copper batch.

The 3D view uses HDR tone mapping, 4× multisample anti-aliasing and two 2048-pixel sun shadow maps. Launch with `--low-graphics` to skip HDR and multisampling and use smaller 1024-pixel maps with simpler filtering. Hold F5 in each mode and compare the flywheel, railings and shadows on the floor.

The executable embeds the artwork and fonts. Include both license notices from [assets/fonts](assets/fonts) when distributing a build.

## Review a build

See the [Workshop Yard test card](planning/prototype-0.0.1.md) for results and remaining hands-on checks. [Project status](planning/README.md) covers upcoming milestones.

For a hidden visual check, run the executable with `--review` from an empty writable directory. It saves five PNGs and exits. With FFmpeg and ffprobe on PATH, run `.\tools\record-playtest.ps1 -Exe .\target\prototype\solfall.exe` from the project root to create a 15-second game-only MP4 and a test report under `captures`.

Run `--review-shadows` in both graphics modes to check live sunlight. A hidden window measures the light on two patches of the sprint lane before a test block appears, after it moves and after it disappears. A missed shadow or a patch that stays dark returns a nonzero exit code.

Run [Bevy MCP gameplay checks](tools/mcp/README.md) to drive a hidden development build through the real input systems. The ordinary game has no remote server.

For a 16-second camera tour, launch with `--demo=valley`. The window closes automatically and never grabs the cursor. Use `--review-valley` from a separate empty folder for six hidden stills, including the outer river and ridge. Terrain generation, resource reserves and rendering live in [src/valley](src/valley.rs).

Start with [src/main.rs](src/main.rs). The runtime and its tests live in [src](src). [tools](tools) holds the recording script. Local builds and captures stay out of Git. Source changes are grouped by purpose so a reviewer can read one commit at a time. For a bug report, include the revision, steps to reproduce, expected and observed behavior and relevant test output.

The [factory simulation](crates/solfall_sim/src/lib.rs) runs independently at 20 steps per second. Run `cargo test --locked --profile prototype -p solfall_sim` to check recipes, utilities, transport and save recovery without loading a renderer. The [First Shift scenario](crates/solfall_sim/tests/first_shift.rs) exercises the production path from an empty inventory to the first solar reading. The playable integration is in progress.

The [operator panels](crates/solfall_console/src/lib.rs) expose inventory, machine controls, research, routes and the six-coil order as data and typed actions. Run `cargo test --locked --profile prototype -p solfall_console` to exercise them without starting Bevy. The [opening session](crates/solfall_console/tests/opening.rs) follows the actual buttons from an empty pack to the first completed study.

The [Bevy station screen](src/console_view.rs) renders those panels. Test the bindings with `cargo test --locked --profile prototype -p solfall --lib console_view`. The valley host is responsible for opening the screen, checking reach and clearance, and applying each action. The screen is available to the host as a plugin. It is not yet bound to a key in the valley.

## Design and art

[Design decisions](planning/decisions.md) · [Art direction](art/direction/README.md) · [Illustrated design book](design/Solfall-Planning-01.pdf) · [First Early Access plan](planning/early-access.md) · [Solo scope](planning/solo-scope.md) · [Utilities](design/utilities.md)

The design volumes describe the planned game and contain story spoilers. The illustrated PDF captures the first planning edition.

| Volume | Read online |
| --- | --- |
| 01 | [Life on Earth](design/01-life-on-earth.md) |
| 02 | [The sixteen chapters](design/02-progression.md) |
| 03 | [Research and discovery](design/03-research.md) |
| 04 | [The dying Sun](design/04-story.md) |
| 05 | [The industrial economy](design/05-industry.md) |
| 06 | [Architecture and districts](design/06-construction.md) |
| 07 | [The solar system](design/07-space.md) |
| 08 | [The Industrial Ark](design/08-industrial-ark.md) |
| 09 | [Bevy and the player experience](design/09-technology.md) |
| 10 | [Development and validation](design/10-roadmap.md) |
