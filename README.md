# Solfall

Build your first steam workshop beside a river. Grow it into a solar system of factories. When the Sun fails, take one ship beyond Sol.

**Prototype 0.0.1 · The Workshop Yard** · First-person industrial survival · Low-poly 3D · Bevy and Rust

[Current plan](planning/README.md) · [Design decisions](planning/decisions.md) · [Art direction](art/direction/README.md) · [Illustrated design book](design/Solfall-Planning-01.pdf)

[Prototype 0.0.1](planning/prototype-0.0.1.md) · [First Early Access plan](planning/early-access.md) · [Solo development scope](planning/solo-scope.md) · [Power, steam and fluid transport](design/utilities.md)

## Play the prototype

On the development PC, open `Current Version/Solfall.exe` in the desktop project. For a clean checkout, see [building and testing](TESTING.md). The local Windows executable includes all art and interface elements. Builds stay out of Git. This version tests first-person movement, collisions and industrial scale. The boiler and crusher are fixed models.

## Design library

The ten Markdown volumes are the editable source of truth. The illustrated PDF is a snapshot of planning edition 01. The campaign and story volumes contain full spoilers.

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

## Project layout

- **design/** holds the campaign, systems, balance targets and technical proposals.
- **art/direction/** holds reference images and the reasoning behind style choices.
- **planning/** tracks approved decisions, open questions and the next design session.

Keep planning changes small enough to review by subject. Update the relevant volume and record major decisions in the same commit. When implementation begins, keep Rust source in `src/`, runtime content in `assets/` and tests in `tests/`. Keep local builds, captures and saves out of Git.
