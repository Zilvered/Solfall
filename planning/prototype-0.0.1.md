# Prototype 0.0.1 · The Workshop Yard

**Implemented prototype.** Windows PC, Rust and Bevy, single player, first person. See [Run the game](../README.md#run-the-game) for build instructions and controls. Values below are starting points to tune with a playable test. Record actual results in the test card at the end.

## What this prototype must answer

Can a player comfortably walk through a workshop, see where equipment would fit and judge distances from eye level? If a doorway feels tiny or the center of a gauge is hard to inspect, changing a few test shapes is cheap. Rebuilding every machine around an untested camera is expensive.

The finished artifact for this milestone is a small local Windows build that opens directly in a fixed yard. A tester should finish a lap in under five minutes and be able to restart it with one key. This is a development build. The first electric plate is the later demo milestone. The [automated LV factory](early-access.md) is the first Early Access endpoint.

## Scope and controls

| Input | Behavior |
| --- | --- |
| WASD | Move relative to horizontal facing. Diagonal speed matches straight speed. Looking straight up never makes the player fly |
| Mouse | Turn freely left and right. Clamp vertical look to ±85°. Use the same sensitivity at different frame rates |
| Hold left Shift | Sprint on open ground. No stamina resource |
| Space | Jump once from the ground. A held key never repeats a jump |
| Escape | Pause movement and release the pointer. Show Resume, Reset and Quit in a minimal panel |
| Click Resume | Capture the pointer, clear stale input and continue without a camera jump |
| R | Return to the marked starting point with the same view and zero velocity. Also available while paused |
| F3 | Toggle version, FPS, position, horizontal speed, grounded state, field of view, look mode, peak frame time and horizontal mouse samples |
| F4 | Switch between smooth and raw mouse look during play |
| Hold F5 | Turn at 45° per second with mouse input bypassed |
| Window loses focus | Pause, release pointer and clear held keys. Stay paused on return until explicitly resumed |

Keep a small center dot. No hotbar, player body, hands, head bob, sprint zoom, motion blur, shake or forced camera tilt. Silence is fine. Include standard window close behavior. Use one sun direction with live shadows on the floor and workshop materials. Compute contact shading for the fixed machines at startup. Let the tester adjust sensitivity and field of view in session. A full options screen and persistent preferences can wait.

### Tuning sheet

| Property | First trial | How to judge it |
| --- | --- | --- |
| World units | 1 world unit = 1 m, vertical axis Y | Compare a 1 m reference cube with a 2 m floor bay |
| Upright collision body | 1.80 m overall height, 0.30 m radius | Clears a 1 m doorway. Stopped by a 0.50 m gap |
| Camera | 1.65 m above feet, level at reset | A horizontal line at eye height meets the center dot |
| Field of view | 70° vertical initially. Try 60° and 75° | Choose the narrowest comfortable view that keeps nearby work legible. Record aspect ratio |
| Walk and sprint | 5 and 8 m/s | Rolling 10 m takes 2.00 and 1.25 seconds |
| Jump | 1.00 m rise, 35 ticks airborne on level ground | Clear a 0.5 m hurdle, land on the 1 m cube and stop at a 1.05 m obstacle in the controller test |
| Controller | Start with a 60 Hz movement step and smooth the camera between steps | Compare a frame-limited 30 FPS run to 60 FPS. The future 20 Hz production simulation is separate |

Use a simple upright character controller against stationary collision shapes. If evaluating an existing controller, check compatibility with the chosen Bevy release before adopting it. Choose one method and keep it behind the movement controls. No custom general-purpose physics engine. Keep camera responsiveness independent of rendering speed. Tune movement for precise stops near machinery.

## A single hand-built test yard

A **24 × 16 m** pad fits twelve by eight standard 2 m floor bays. Slab seams mark the 2 m grid. Enclose the perimeter with simple collision and make the far edge 4 m tall for a wall-height reference. Reserve the southern 4 m for the timing lane. The sketch shows the approximate layout.

```text
                         NORTH
┌────────────────────────────────────────────┐
│  4 m wall with eye line   corner   0.5 gap │
│                                            │
│   boiler    2 m aisle    crusher    thin   │
│   dummy       gauge       dummy     wall   │
│                                            │
│  1 m cube    doorway     0.5 m jump block  │
│                                            │
│  Spawn →    |-------- 10 m --------|       │
└────────────────────────────────────────────┘
                         SOUTH
```

- Spawn facing east with 4 m of run-up before the timing stripe and room to stop after the finish. Add a visible restart mark. The timing lane stays unobstructed.
- Make a free-standing doorway with a 1 m wide × 2 m high clear opening and solid header. A separate 0.5 m wide slot must stop the body. A 0.2 m thick wall and L-shaped corner test sliding and tunneling.
- Build one 1 m cube and one 0.5 m high hurdle. Use the cube to check a landing at maximum jump height. Use a wall marked at eye height to check the camera.
- Stand a 2 × 2 × 3 m boiler shape opposite a 2 × 2 × 2 m crusher shape with 2 m clear between their fronts. Add a 0.25 m diameter gauge centered 1.4 m up, a pointer and a marked port. Use simple low-poly copper, dark steel and painted teal accents from [art direction](../art/direction/README.md). They stay fixed and do no work.
- Answer three questions in the aisle. Can you identify the machine fronts from the doorway? Can you read the pointer from a marked 2 m approach at the end of the aisle? Can you turn around and move away without touching a collider you cannot see? Try 1.5 m and 2.5 m aisle widths only if the baseline feels wrong.

## Build order once development is requested

Allow roughly 2–4 part-time weeks as a review window for a first project. Record actual focused hours. A delay triggers a smaller test or a revised estimate. It does not justify skipping collision or packaging.

| Task | Work in order | Exit proof |
| --- | --- | --- |
| 01 · Establish the project | Check the existing private Git repo and installed Windows build prerequisites. Verify a compatible Rust, Bevy and controller selection. Pin the chosen versions and lockfile. Work in the existing standalone project | A clean launch opens one window labeled Solfall 0.0.1. It closes normally. Record the repeatable local build command |
| 02 · Establish scale | Add flat ground, daylight, 1 m cube, eye line, spawn marker and lane. Keep movement settings and dimensions in one place | The level view matches the stripe. A clean restart faces down the lane |
| 03 · Look and recover | Add pointer capture, yaw and pitch, pause, focus handling and reset | Alt-Tab, resume, reset, resize and quit work before adding interactions |
| 04 · Move | Add walking, sprint, gravity, single jump, ground checks and the small diagnostics overlay | Complete both timing runs. No diagonal boost, hovering, repeated jump or input after pausing |
| 05 · Collide | Add solid bounds, doorway, thin wall, inside corner and hurdle. Recover to spawn if outside the pad or below the floor | Walk the collision checks at both frame caps. No tunneling, snagging, walking through walls or permanent falls |
| 06 · Check factory scale | Add the two inert props and clear aisle. Observe from the gauge, doorway and far end of the yard | Record the chosen camera, comfortable service distance and floor scale. Keep one screenshot at eye level |
| 07 · Package and hand off | Build a local Windows testing folder with the executable, required assets and short controls note. Run from that folder with the editor closed and outside the source tree | Complete the test card below. Keep local builds and captures out of Git. Commit source, lockfile, build notes and test results only |

**First working session:** stop at tasks 01–02 if that uses the evening. The useful outcome is a repeatable launch with a correctly sized floor and camera. Target tasks 03–04 next, then the collision and scale pass. If time runs long, cut alternate aisle comparisons and extra prop detail first.

## Test card · automated results and remaining hands-on review

Record build commit, Windows version, CPU, GPU, resolution, aspect ratio, graphics preset, FPS cap, sensitivity, vertical field of view, controller values and tester notes. Keep the controller checks separate from a later benchmark on ordinary hardware. Avoid treating this nearly empty scene as evidence of full-game performance.

| Check | Expected behavior | Result |
| --- | --- | --- |
| Cold launch and idle | Versioned window, correct orientation, no drift or jitter for 30 seconds | Idle simulation passed. Launch captured in hidden mode |
| Look | Stand still and hold F5. Compare that turn with a slow mouse turn in both F4 modes | The mouse bypass passed its automated check. A live comparison at 160 Hz remains open |
| Speed | Walk 10 m after a running start in 2.0 ± 0.1 s. Sprint in 1.25 ± 0.1 s. Repeat with diagonal keys aimed along the lane. Use crossing timestamps or captured frames for timing | Passed at 30, 60 and 144 simulated FPS |
| Doorway | Pass five times in both directions. The narrow slot always blocks. Jump under the header without clipping | Controller and yard tests passed |
| Contact | Sprint at the thin wall. Hold into the corner for 3 seconds, slide along the wall and back out without sticking | Controller tests passed |
| Jump | Clear the hurdle, land on the 1 m cube and hold Space through landing without jumping again | Yard and controller tests passed. The recorded jump peaked at 1.000 m |
| Focus and recovery | Alt-Tab mid-stride, return paused, resume without spinning. Reset airborne and while paused. No residual drift | Synthetic input passed. Check native focus switch |
| Rate independence | Repeat the lane, wall and jump checks at 30 and 60 FPS with low graphics. Same outcomes | Simulated frame rates passed. No hardware benchmark |
| Scale | Read the gauge, identify ports and turn comfortably in the aisle. Record subjective issues separately | Gauge and aisle captured. Personal comfort pending |
| Package | Open the copied test build twice, reset and exit. No missing assets, terminal commands or editor required to play | Two hidden launches passed, including the extracted ZIP |

**Ready for 0.0.2** when all mandatory checks pass in the local package, the developer is comfortable with the camera and the chosen dimensions are recorded. If walking still feels wrong, fix it here.

## Deliberate exclusions

No player placement, rotation tool, snapping, recipes, resource collection, working pipes, inventory, hunger, world generation, save format, machine animation, multiplayer or campaign. Static floor marks show future spacing. **0.0.2** reuses this same test yard for placing, rotating and dismantling a complete object. Introduce save and restore with the first persistent edits. **0.0.3** adds inventory, gathering and crafting. **0.0.4** adds mining and smelting.

[Current plan](README.md) · [Architecture and districts](../design/06-construction.md) · [Development roadmap](../design/10-roadmap.md)
