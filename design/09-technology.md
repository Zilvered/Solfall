# Volume 09 — Bevy and the player experience

### How Bevy would serve Solfall

#### Architecture proposal • no implementation

Use Rust and Bevy for a local-first PC game. Separate authoritative production from the first-person presentation. Keep the world playable without a network connection. Treat the simulation as something that can run a test factory without a camera. Rendering, sound and the interface observe the same committed changes.

| Area | Owns | Must prove early |
| --- | --- | --- |
| World | Seed, terrain tiles, resource volumes, authored sites and edits | A saved cut and a bridge survive regeneration. |
| Construction | Grid anchors, footprints, snapping, openings, ports and occupancy | One plan works rotated on a slope and mirrored across a road. |
| Industry | Recipes, inventories, energy, fluids, heat, machines and wear | Turning off a pump isolates the right fault. |
| Transport | Belts, junctions, rails, containers, missions and transits | No loss on a merge, a full station or a reload. |
| Research | Discoveries, project queue, computation and evidence | A completed batch proves its objective once. |
| Places | Room checks, building ownership, districts and survival | A missing wall affects one bonus and no machine stock. |
| Campaign | Stability, messages, ship stages and finale state | A rehearsal can never complete the campaign. |
| Presentation | Meshes, motion, audio, labels, maps and accessibility | A player can diagnose a jam with sound and color off. |

#### Public branding

Keep Solfall as the stable internal identity. See the [project plan](../planning/README.md#project-identity) for the current public name. When implementing the UI overhaul, put the display name, optional tagline and references to replaceable logos and icons in one branding configuration. Use it for the window title, menus, credits, launcher labels and packaged display metadata. Let the title fit longer names and allow the tagline to be omitted.

Keep the repository, Rust package and crate names, executable paths, launch commands and tool identifiers stable. A shortcut can display the public title while still launching the same executable. Keep the [save locations](../src/checkpoint.rs), settings, save format and persistent IDs independent of the display name. A branding change alone should require no save migration.

Keep editable titles and logos separate from gameplay footage and background art. Retain reusable source files for store capsules, channel banners and trailers so a title change only requires replacing the branding layers and exporting again.

#### One simulation step

Accept and order player intentions. Apply valid edits and mark changed networks. Rebuild affected connections. Determine available power and fluid budgets. Resolve transport proposals, then machine reservations and outputs. Advance research, orders and milestones. Commit receipts. Publish a read-only view for frames between steps.

#### Factory simulation milestone

Run alongside the UI and inventory overhaul. Keep one authoritative clock at 20 steps per second in the Rust simulation. Start by measuring the current implementation without a camera. Preserve its observable results for comparison, using the [utility acceptance run](utilities.md#keep-the-model-small) to check correctness. Measure each change on the same workload before combining optimizations.

| Order | Work | Behavior to preserve |
| --- | --- | --- |
| 1 | Index incoming and outgoing connections by station and port. Cache network membership and rebuild affected sections on edits or load. Reuse demand buffers. | A disconnected machine loses supply on the correct step. Shared boilers still allocate work fairly. |
| 2 | Let idle machines sleep. Register wake conditions for ingredients, output space, power, steam, coolant, repairs, recipe selection and player controls as applicable. | A blocked machine resumes on the first eligible step. Removing a machine cancels pending work. |
| 3 | Schedule completion for uninterrupted recipes. On interruption, settle delivered work and costs up to that step, invalidate the pending completion and resume from saved progress. | Keep step-by-step allocation for changing supply, heat or shared turns. Never grant work for unpaid energy or issue duplicate receipts. |
| 4 | Keep belt arrival times. Queue the next due arrival and wake blocked transfers when space opens. Group uninterrupted runs using ordered items and gaps where useful. | Preserve travel time, capacity, item identity, backpressure and the existing splitter and merger turn order. |
| 5 | Store frequently accessed machine state together, separate from recipes, labels and meshes. Profile memory traffic and allocations. | Stable IDs survive removal, rebuilding and save/load. |
| 6 | Test parallel updates for independent groups only after profiling. Resolve shared transfers and wake events in a stable order. | Keep the simpler serial path wherever parallel work adds overhead. Compare results across thread counts. |

**Utilities.** Cache the layout of each connected workshop. Recalculate supply and demand when operating conditions change. Continue accounting for actual consumption, storage, losses and overloads each affected step. As voltage tiers arrive, preserve transformer limits and allocation priorities.

For fluids, model connected sections with a shared quantity, capacity, fluid identity and throughput limit. Separate sections at pumps, valves, filters and processing boundaries. Test splits, joins, full tanks and interrupted feeds for conservation. Reserve temperature, pressure, material compatibility and contamination for recipes that need them. Use the current water and steam systems for the first checks. Later chemistry content can follow the benchmark.

**Rendering and distance.** Publish committed state for the UI and renderer. Batch repeated meshes with GPU instancing, cull hidden objects, simplify distant models and reduce animation updates independently. Keep production running when a factory leaves view. Only skip a stretch of simulation when all inputs and constraints remain predictable through the next event. Fall back to normal steps whenever that cannot be guaranteed.

#### Simulation release checks

1. Build a repeatable simulation-only test using real recipes, inventories, belts and shared utilities. Fix the starting state, input supply and player actions. Compare a busy factory with the same layout starved, blocked, restarted and interrupted by edits. Count machines actually doing work separately from installed machines.
2. Measure the current and optimized versions at 1,000 and 5,000 active machines. Start smaller to locate regressions. Probe 10,000, then 25,000 and 50,000 as exploratory stress runs when capacity permits. Stop at resource limits and report the largest completed workload. Keep the [factory scaling targets](#factory-scaling-targets) as long-term goals.
3. Record build, CPU, RAM, workload, completed steps per second, median and 95th-percentile step time, worst stall, peak memory and time spent on machines, transport and utilities. Run without frame pacing to measure capacity. Investigate steps approaching the 50 ms budget. Aim initially for under 10 ms of simulation work per step to leave room for the rest of the game.
4. Compare the optimized and reference runs at identical step counts, including mid-cycle save/load, power cuts, simultaneous arrivals and leaving and returning to the factory. Check inventories, in-flight cargo, energy, fluids, partial progress, turn order and receipts. Resolve unexplained differences before release.
5. Replay each proposed public stage in the game on both [hardware targets](#low-end-pc-support) at native resolution. Compare production with the simulation-only run. Measure frame times separately while walking through the busiest area, opening a machine and clearing a jam. Verify normal stages sustain 20 steps per second. Label overloads as stress results and report any slowdown. Community testing can begin while we work toward 30 FPS with 5,000 active machines.

#### Engine choices to defer

Decide the engine release, terrain library, collision library and asset tooling after a narrow compatibility study. Prefer a pinned release with working Windows packaging and measurable frame pacing. No version in an exploratory manifest commits the project. Keep the design and data independent of an engine revision.

### A factory beyond the horizon

#### Work happens once

Keep machine definitions separate from their runtime state. A visible motor has a shaft, material and sound. The production simulation needs the recipe, inventory, connectivity and progress. Animate the shaft from actual work. Store a belt as ordered segments and gaps. Draw boxes near the observer. Represent the far end as rate and occupancy data with conservation checks.

| Distance | Representation | What stays exact |
| --- | --- | --- |
| Workshop | Live machines and local interactions | Ports, goods, timings, sensors, collision |
| Across town | Simplified geometry, full network boundaries | Power draw, transfer reservations and train schedules |
| Another continent | Certified production intervals and queued arrivals | Inventory, limits, fuel, wear, storage and depletion |
| Another world | Metered service contracts | Unique freight IDs, throughput, production and outages |

#### The handoff

Freeze at an agreed simulation step. Record stock, partial cycles, energy, thermal state, in-flight payloads and outstanding receipts. Give ownership to the remote service. Advance only until a known constraint changes. If unexpected control logic cannot be simulated safely, hold the affected job, explain why and offer a supported contract layout.

On return, settle the last interval and construct the scene from those balances. A truck never exists simultaneously in a remote order and a local garage. A stopped tank cannot continue selling output. The remote model must match a fully observed reference line over the same duration.

#### Rendering plan

Use regional coordinates and a local render origin. Batch repeated components by material. Keep far factories as silhouettes and light groups. Stream the dock around occupied rooms. Cap visible drone actors at eight for the entire world while 128 assignment records continue. Render the swarm by sector. Keep a low-detail substitute for every costly effect.

### Saves, teams and a world worth protecting

| Subsystem | Authoritative records |
| --- | --- |
| Research | Team ID, projects, dependencies, escrowed packs, partial work, tests completed, sample credits and unlock timestamps |
| Industry | Station ID, bounds, specialization, machine ownership, modifier version, reserved capacity and production totals |
| Computing | Nodes, available CP/t, energy and cooling permissions, job assignments and durable work remainder |
| Space and logistics | Mission ID, source and destination, payload, debit receipt, transit state, arrival record and recovery action |
| Story | World solar milestone, team discovery records, dialogue receipts, accessible terminals and journal entries |
| Megaprojects | Stable project and stage IDs, accepted material counts, active blueprint version, geometry completion and benefits |
| Archive | Registered samples, credited deposits, source snapshots, optional memories and per-world metrics |
| Finale | Crew and vessel, checkpoint ID, emergency state, completed actions, countdown record, ending receipt and replay data |

#### Saving the last good state

Each long-lived object receives a stable save ID. A runtime entity handle can change after a load. Persist the seed, generator revision, modified terrain, inventory, last committed step and asset schema. Write a new snapshot, reopen and validate it, then promote it. Keep rolling autosaves, manual milestones and a protected pre-departure slot.

#### Transaction example

A freighter reserves 48 optical components. Departure assigns its payload to flight 71. Arrival commits a destination receipt for flight 71. Only that receipt releases the reservation. If the host stops between stages, recovery checks the receipt before attempting a second delivery. No second stack can appear. A rejected flight keeps the original manifest.

#### Co-op after solo

Propose private sessions for two to four players with a host-owned save. Share research, solar state, building permissions and the mission ledger. Distinguish visitor, operator, engineer and owner. Mark personal storage and homes. Require a crew vote for departure. Run the finale on an isolated save branch, with a reconnect policy and an agreed pause. Never roll back someone else's work to retry a launch.

### The instruments are the interface

#### What stays on screen

A small reticle, tool strip, satiety arc, one pinned job and a context card at 85% of the default panel scale. Fade inactive elements. A station card shows name, recipe, last output, missing supply and time to stall. Expand it to a local graph. Retain the cursor location and selected machine when returning from a recipe.

| View | Question it answers | One useful action |
| --- | --- | --- |
| Shift report | What changed while I built the roof? | Jump to the first stopped machine. |
| Production graph | What is preventing 24 ingots/min? | Select the undersized lift. |
| Power board | What will trip if I start the forge? | Schedule a load or set reserve priority. |
| Logistics map | Which of my deliveries is late? | Trace its manifest to the blocked dock. |
| Research desk | What can I test with this stock? | Reserve a project or pin a missing part. |
| Building survey | Why did I lose a star? | Walk to the first measured failure. |
| Archive | What will go with me? | Record a room or schedule a replacement. |

#### Defaults and comfort

Start at 50% master audio and zero music, with separate machinery, voice and warning controls. Let users opt into original music later. No forced narrator introduction. Offer readable scaling independent of resolution, scalable subtitles, remapping, hold/toggle choices, field of view, motion reduction, no head bob, flash reduction, contrast themes and persistent text alerts.

#### Accessibility is functional

A stalled belt carries a broken-chevron symbol in addition to its amber light. The timer announces milestones in text. Allow keyboard-only menu focus and a single-click alternative to dragging. Keep hints opt-in. Make warning details available after the event. Provide an unlimited planning pause in solo and a clearly explained emergency assist mode.

### A visual language of work

#### One place across sixteen chapters

Art direction starts with river clay, blackened firebrick, timber frames and spun copper. The first powered workshop gains painted sheet steel, exposed terminal covers and ceramic insulators. Clean fabrication introduces ivory panels and narrow inspection glass. By orbit, dense ceramic shielding and thermal vanes frame the same brass service handles used at home.

| System | Shape language | Sound and motion |
| --- | --- | --- |
| Water and steam | Round flanges, fluted valves and paired blue-white bands | Breathing pump, visible condensate, pressure whistle |
| Electrical | Ribbed insulators and a stamped grade plaque | Relay click, transformer hum, trip clack |
| Solids | Wide recessed trays and chevron rollers | Different impacts for ore, plate and sealed cases |
| Chemistry | Double wall, sample tap, patterned collar | Bubbles, valve flutter and a distinct drain rhythm |
| Data | Split rectangular socket and pulse strip | Short transfer tick only at close range |
| Emergency | Raised crossbar and diagonal stripe | Low alarm, text banner and floor guidance |

#### Make the player the artist

Use interchangeable cladding, frame types, window depths and roofs. Provide enamel paint, stenciled numbers, readable signs, directional decals, strip lights and floodlights. Set a site palette once and inherit it across new builds. A weathering control can show age without changing reliability. Let a player choose which surfaces remain immaculate.

#### What the mix protects

A user should hear a nearby bearing slow without listening to thousands of motors. Group distant machines by building, attenuate through walls and duck machinery under an urgent voice. Preserve one recorded sound from the first successful crusher. Echo its rhythm in the shipyard's last release latch. The late game should sound familiar even with music muted.

### Performance is part of the economy

#### Low-end PC support

Keep the same factory playable on older PCs throughout development. Every graphics preset must preserve simulation accuracy, production rates, controls and access to gameplay information. The following are engineering targets pending measurement. Record any hardware substitutions and untested configurations.

| Test PC | CPU | GPU | System RAM | Display target for the first release |
| --- | --- | --- | --- | --- |
| Low-end candidate | Core i5-4570 | GTX 750 Ti | 8 GB | 720p and 900p, 30–60 FPS |
| Recommended reference | Ryzen 5 3600 or Core i5-10400 | GTX 1660 Super or RX 5600 XT | 16 GB | 1080p, 60+ FPS |

On each candidate, first check startup, graphics API and driver compatibility, loading and saving. Investigate Intel UHD 630 and AMD Vega 8 separately at 720p. Record shared memory use and paging on integrated GPUs. Check that an 8 GB system has room for Windows and the game during loading, play and autosaves.

#### Proposed graphics presets

| Setting | Potato | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- | --- |
| Dynamic shadows | Off | Basic | Medium | High | Ultra |
| Reflections | Off | Off | Basic | High | Ultra |
| Vegetation detail | Minimal | Reduced | Normal | Dense | Dense |
| Machine animation | Essential | Nearby | Normal | Full | Full |
| Atmospheric effects | Off | Minimal | Normal | High | Ultra |

Preserve visible resource locations, item movement cues, hazards and machine fault indicators. Check text and icons at 720p. Profile distant models, repeated meshes, foliage, belt rendering and terrain streaming first. Verify idle-machine scheduling and distant factory calculations against a continuously simulated control before adopting them.

#### Advanced Graphics

Build this menu during the UI and inventory overhaul. A preset fills in the controls. Editing a value switches the label to **Custom** and keeps unrelated values intact. Let players apply, cancel, reset one setting or restore defaults. Save confirmed choices across launches. Automatically revert display changes if the player cannot confirm them.

Each entry below is an independent control. The ranges and quality levels are starting points for testing. Show units, explain the visual change and likely performance cost, and flag restart requirements. Explain unavailable options and dependencies. Preserve the player's choice when a parent effect is temporarily disabled.

| Display | Proposed choices |
| --- | --- |
| Resolution | Supported display resolutions |
| Display mode | Windowed, borderless, fullscreen |
| Frame limit | 30–240 FPS or unlimited |
| VSync | Off, on |
| Vertical field of view | 60–120° |
| Anti-aliasing | Off, FXAA, MSAA 2×, 4× or 8× where supported |

| World detail | Proposed choices |
| --- | --- |
| Terrain render distance | 100–4,000 m |
| Object render distance | 25–1,000 m for general props |
| Machine render distance | 25–1,000 m |
| Vegetation render distance | 0–500 m |
| Grass render distance | 0–150 m |
| Conveyor item render distance | 5–250 m |
| Machine animation distance | 5–250 m |
| Particle render distance | 5–250 m |
| Model detail (LOD) | 25–200% of standard transition distances |
| Vegetation density | 0–100% |

| Shadows and lighting | Proposed choices |
| --- | --- |
| Dynamic shadows | Off, on |
| Shadow map resolution | 512, 1,024, 2,048 or 4,096 pixels per side |
| Shadow distance | 5–300 m |
| Shadow cascades | 1–4 |
| Shadow filtering | Hard, soft, high quality |
| Contact shadows, machine shadows, vegetation shadows, local light shadows | Separate on/off switches |
| Maximum dynamic lights | Adjustable light count |
| Ambient occlusion, global illumination | Separate off, low, medium, high selectors |

| Factory visuals | Proposed choices |
| --- | --- |
| Conveyor item density | 10–100% of visual samples |
| Distant belt simplification | Off, on |
| Machine animation update rate | 5–60 FPS or uncapped |
| Steam density, smoke density, sparks and welding effects | Separate 0–100% sliders |
| Visible fluid animations | Off, on |
| Machine indicator distance, factory light distance | Separate distances in meters |
| Distant factory simplification | Off, on |

| Environment and post-processing | Proposed choices |
| --- | --- |
| Texture resolution | Low, medium, high, ultra |
| Anisotropic filtering | Off, 2×, 4×, 8×, 16× |
| Water reflections, water surface detail, cloud quality, volumetric fog, weather effects, screen-space reflections | Separate quality selectors with an off option where applicable |
| Bloom, motion blur, depth of field, lens flare, screen shake | Separate on/off switches. Default motion blur and shake to off. |

Rendering distance, animation rate and effect density must leave simulation timing, inventories, power, fluid flow and production unchanged. Keep resource locations, belt direction, blockages, hazards and machine faults readable even at minimum detail. Keep critical alerts available beyond the indicator distance.

#### Graphics checks before the public benchmark

1. Provide a live FPS counter, frame-time graph and estimated graphics memory use where available. Label estimates and indicate missing measurements. Verify keyboard navigation and readability at 720p.
2. On both [target PCs](#low-end-pc-support), exercise every control in a scene that shows its effect. Check extremes, unsupported combinations, display rollback, reset and persistence after restart. Record any unverified controls.
3. Use the same settings in the game and benchmark. Save a versioned snapshot of every requested and effective value in each local report and optional submission, including disabled effects, hardware fallbacks and overrides. Keep settings fixed during each measured run.
4. Repeat the same route with only shadow distance changed, then repeat for object distance. Show the differences in settings and frame times. Reload the original settings and reproduce the baseline. Compare production counts at equal simulation ticks and report any slowdown separately. Verify that custom runs with different effective settings remain distinguishable even if both started from the same preset.

#### Native rendering targets

Render the 3D scene at 100% of the selected output resolution. Keep resolution selection and independent UI scaling available. Exclude DLSS, other upscalers, dynamic resolution and frame generation from the benchmark and Early Access plan.

Record internal and output dimensions for each run. Verify they match throughout the route before counting a result toward a target. Report rendered FPS, frame times and simulation steps per second separately. When a scene misses its target, profile CPU and GPU time on the same route and repeat after each optimization.

#### Factory scaling targets

The primary long-term test is a working late-game factory with 5,000 active machines on the low-end PC. Aim for at least 30 median FPS at native 720p while sustaining 20 simulation steps per second. Use the 1,000-machine run to track progress and 10,000 machines to probe limits.

Connect production lines through shared power, belts, pipes and storage. Walk through the busiest area, inspect a machine, clear a blockage and return from a distant part of the factory. Check that controls stay responsive and distant lines deliver the expected output. Record frame-time spikes and production totals for each part of the route.

Use median FPS on the same route at 720p Potato and 1080p Low respectively. Log 900p separately. These are long-term stress targets. The [First Shift release checks](../planning/early-access.md#release-gates-and-cut-order) use a smaller playable factory.

| Active machines | Low-end FPS | Reference FPS |
| ---: | ---: | ---: |
| 10 | 60 | 120 |
| 100 | 45 | 90 |
| 1,000 | 30 | 60 |
| 5,000 | 30 | 45 |
| 10,000 | 25 | 30 |

Count machines doing work. Record recipe mix, belt and pipe loads, visible machine count and camera route. Keep inputs supplied and outputs moving. Check that both PCs sustain 20 simulation steps per second and produce identical quantities over the same number of steps.

#### Reference machine

Target 1080p on a Ryzen 5 3600 or Core i5-10400, GTX 1660 Super or RX 5600 XT, 16 GB system RAM and an SSD. Profile the simulation and renderer together on that class of PC. The developer's faster machine can find defects. It cannot establish minimum performance.

| Stage | Baseline | Enhanced lighting |
| --- | --- | --- |
| Early game | 90+ FPS | 60 FPS |
| Mid game | 60+ FPS | 45 FPS |
| Late game | 45+ FPS | 30 FPS |
| Endgame | 30+ FPS | 25 FPS |

#### A standalone interpretation

Use Low for baseline measurements and High for enhanced lighting. Target 20 simulation steps per second throughout, independent of frame rate. Treat 30 FPS in the busiest reference baseline scene as a provisional floor. Simplify rendering while preserving factory functionality.

Propose a steady working set below 8 GB and a peak below 10 GB on the reference PC. These are whole-process budgets to validate. Track graphics memory separately. Allocate a bounded live-work budget across worlds. A starting experiment uses 25 detailed work regions shared by all activities, with metered simulation beyond. Measure region size before making it a user setting.

#### Benchmark procedure

| Scene | What to measure |
| --- | --- |
| Steam and LV | Time to first copper and circuit. Compare group extraction on and off. Count idle time, hand crafts and shortages. |
| MV through IV | Run stock terminal orders, ore washing and one remote supply contract. Travel away and back. Compare items, energy, wear and elapsed work with a continuously loaded control. |
| LuV through UHV | Add a cleanroom and cryogenic return, then a full output tank. Stop, save and reopen. Verify no paid order repeats. |
| UEV through OpV | Run the swarm, 128 fleet jobs, eight visible drones, 64 lanes and 25 live regions. Enter the ark while a blueprint builds. Measure spikes during room scans and cargo arrivals. |
| MAX | Save the checkpoint, run all 15 minutes, retry once and launch early once. Verify the bronze message, boundary completion and replay. |

Warm up for five minutes and measure ten on the same route. Record median and slowest 1% frame behavior, 95th-percentile simulation time, memory, save size, streaming stalls and machine utilization. Stay below 50 ms per step with headroom. Report what changed. Lower effect density, scan frequency and live detail before raising the minimum PC.

#### Public factory benchmark

After the UI and inventory overhaul, publish a free standalone Windows build on GitHub Releases. Use the shipping renderer, normal game clock and real production systems. Run offline without an account or a player save. Keep the longer [internal benchmark](#benchmark-procedure) for sustained load checks.

**Proposed route.** Fix the world seed, starting stocks, camera path and production layout for each stage. Time loading and warm-up separately. The full route takes 3 minutes 30 seconds of measured time.

| Scene | Duration | Workload |
| --- | ---: | --- |
| Valley | 30 s | Travel through forest and open mountain views |
| First workshop | 30 s | Follow ore through working steam machines |
| Small factory | 30 s | 50 active machines |
| Growing factory | 45 s | 250 active machines |
| Large factory | 45 s | 1,000 active machines |
| Optional extreme load | 30 s | 5,000 active machines |

Add stages as the simulation supports them. Verify machine activity and output throughout each run. Allow a stop between stages or during a run. Set a timeout for each stage, keep completed results and label skipped, stalled or incomplete stages. Version the route whenever workloads change.

**Local results.** Show average FPS, 1% low FPS, worst frame time, peak memory and actual simulation steps per second against the 20-step target for each stage. Explain when production slowed even if motion looked smooth. Suggest settings and offer a rerun, a shareable summary and a JSON export. Include build and route versions, resolution, preset, VSync, frame cap, OS, CPU, GPU, driver, RAM and available VRAM details.

**Optional submission.** Show the exact report, purpose, access and retention period before the tester chooses to send each run. Keep names, paths, serial numbers, device identifiers, saves and logs out of reports. Do not retain IP addresses. Keep results local on cancellation or failure and let the tester retry manually.

**Developer review.** In a private dashboard, group results by hardware, resolution, preset, stage and version. Show sample counts and compare matching runs across builds. Investigate frame stalls and simulation slowdowns separately. Reproduce findings on the [target PCs](#low-end-pc-support) before changing published requirements.

**Release check.** Repeat the route on both hardware targets and verify production counts, stage timings and saved results. Test an interrupted run. Confirm offline use and declining submission send nothing, then verify that one approved report appears once in the dashboard with only the previewed fields.
