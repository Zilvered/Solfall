# Solfall

**Workshop Yard 0.0.1b** · First-person industrial game · Rust 2024 and Bevy 0.16.1 · Windows x64

The playable prototype is a 24 × 16 m yard for testing movement, mouse look, collisions and machine scale. Walk the timing lane, clear a hurdle and inspect the boiler and crusher. Both machines are static. Building, production, saves and the campaign are future work.

The long-term goal is to grow a riverside steam workshop into an industrial network across the solar system, then escape before the Sun fails.

## Run the game

On the development PC, open `Current Version/Solfall.exe` from the desktop project. To build from a checkout with Rust and the MSVC build tools installed, run this in the project root.

```powershell
cargo run --locked --profile prototype
```

Use WASD, Shift, Space and the mouse. R resets the route. F3 shows timing and input measurements. F4 switches between smooth and raw look. Escape opens the pause menu.

## Review a build

| Start here | What to look for |
| --- | --- |
| [Changes by version](CHANGELOG.md) | Scope, known issues and the previous build |
| [Code map](ARCHITECTURE.md) | Entry points, frame order, coordinates, collisions and rendering costs |
| [Build and test guide](TESTING.md) | Rust checks, manual route and unattended video capture |
| [Current test card](planning/prototype-0.0.1.md) | Results and remaining hands-on checks |
| [Project status](planning/README.md) | Decisions and milestones beyond the playable yard |

Start with [src/main.rs](src/main.rs). The runtime and its tests live in [src](src). [tools](tools) holds the recording script. Local builds and captures stay out of Git. Source changes are grouped by purpose so a reviewer can read one commit at a time. For a bug report, include the revision, steps to reproduce, expected and observed behavior and relevant test output.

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
