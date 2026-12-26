# Solfall build history

## 0.0.1b · Workshop Yard

[Compare the source with 0.0.1](https://github.com/Zilvered/Solfall/compare/91dcaa1afe1dbd5a758c3a403c967593dabdc7de...prototype-0.0.1b) · [Test guide](TESTING.md)

- Mouse look now smooths uneven movement reports by default. F4 switches to raw input. F3 shows peak frame time and the fraction of frames with horizontal mouse movement.
- Jump height increased from 0.75 m to 0.90 m. Walking speed, sprint speed and machine dimensions are unchanged.
- Muted metal colors, worn lane paint and layered mountain scenery give the yard a more industrial look.
- A hidden scripted run checks the sprint, jump, doorway and turns. The recorder verifies a 15-second MP4. Static review remains available with `--review`.

**Open check** — Compare slow turns in both mouse modes on the setup that showed choppiness around 160 FPS. The simulated input test cannot establish how that mouse and display feel.

## 0.0.1 · First playable yard

[Source at 91dcaa1](https://github.com/Zilvered/Solfall/tree/91dcaa1afe1dbd5a758c3a403c967593dabdc7de)

The first playable build introduced the controller, collision course, timing lane, static machine models, pause menu and four-view screenshot check.
