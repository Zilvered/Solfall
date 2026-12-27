# Project status

**Phase** — First Shift 0.0.2a opens in the valley with playable gathering, [station panels](../README.md#station-panel) and local saves. Local binaries stay out of Git.

## Before development resumes

**Phase 0 · Windows setup pending.** The owner paused the [Nanolize trial](../design/10-roadmap.md#nanolize-trial) for hands-on inventory testing. Resume setup after the playtest fixes. Decision 023 covers evaluation only.

- [ ] Verify Windows and Codex setup in isolation.
- [ ] Compare one Rust task with and without Nano Coding. Test a separate Nanolize rewrite on a small copy.
- [ ] If the pilot passes, [compare both game builds](../design/10-roadmap.md#phase-0-game-comparison) from the same pinned revision. Check gameplay, frame times, build costs and agent usage.
- [ ] Share the comparison table, reviewed visual evidence and estimated tasks needed to recover the rewrite cost. Document any skipped tests.
- [ ] Record the tested versions, results, missing evidence and adoption decision for each tool here. Restore the original setup for any tool we defer.

## Project identity

**Solfall** is the permanent internal name under [decision 021](decisions.md). The working public title is **Last Light Industries**, with the tagline *Outbuild the Sun.* Both public choices are provisional. Use the [branding plan](../design/09-technology.md#public-branding) for UI and packaging work and [review the name before Steam submission](early-access.md#branding-checkpoint).

The [media launch plan](media-launch.md) proposes channel copy, a four-week gameplay series and a future advertising test.

## Low-end PC support

Our primary performance goal is a playable late-game factory with thousands of active machines on a low-end PC. Use the [5,000-machine target](../design/09-technology.md#factory-scaling-targets) to judge progress as production systems mature. This target still needs validation on real hardware.

Apply [decision 020](decisions.md) from the first workshop onward. For each milestone, play the same factory on both [hardware targets](../design/09-technology.md#low-end-pc-support). Check responsiveness, UI readability and production while walking the line. Record regressions and any untested hardware on the milestone test card. Include the [two-line factory and stress test](early-access.md#release-gates-and-cut-order) in release planning.

## UI and inventory overhaul

The [field pack](../README.md#field-pack) now has counted stacks, real hotbar and offhand slots, tool wear, a searchable catalog and favorites. [Pack checks](../tools/mcp/README.md#field-pack) cover keyboard and pointer transfers within the pack. The [crusher, wiremill and LV bender](../README.md#crusher-wiremill-and-lv-bender) share that grid with their live controls. [Crusher checks](../tools/mcp/README.md#crusher-controls) cover blocked output and steam loss. [Wiremill and bender checks](../tools/mcp/README.md#wiremill-and-bender-controls) cover recipe selection, power use, transfers and pausing across tabs.

The [Advanced Graphics](../design/09-technology.md#advanced-graphics) menu supports individual settings, a 15-second preview and restoring choices after restart. Before handing off to the public factory benchmark, compare runs with one setting changed and complete the [benchmark readiness checks](../design/09-technology.md#graphics-checks-before-the-public-benchmark) on both target PCs.

### Hands-on inventory and tools

Keep the field pack's colors, icons and industrial panels. Give the player direct control over individual stacks, held tools and transfers. Apply [decision 024](decisions.md) to the HUD, storage, machines, input hints and saves together.

- **Hands.** Give the pack five rows of ten slots, a separate ten-slot hotbar and an offhand. Show the selected item in first person. Switching hands or scrolling never opens a menu. Mining, chopping and digging require the appropriate equipped tool. Animate contact, show wear, support stronger tools and replace exhausted equipment from spare stock when enabled. Leave branches, grass and loose stone available by hand.
- **Transfers.** Support picking up, swapping and merging stacks, splitting, placing one, distributing by drag, collecting matching items, moving multiple stacks, wheel transfers, number swaps, offhand swaps and recoverable drops. Keep equipment, locked slots, machine input rules and item counts intact through sorting, quick deposits and reloads.
- **Recipes.** Search all items, including undiscovered inventory entries. Browse production and uses, bookmark items, pin a recipe and inspect the ingredient tree, shortages, batch sizes, duration, machine, power tier and fluid requirements. Fill a compatible process from available stock. Support repeating the previous recipe, crafting the maximum and clearing a selection without losing inputs.
- **Footsteps.** Start quieter, soften attacks, vary successive steps and distinguish natural ground from constructed surfaces. Give footsteps an independent saved volume control down to silence. Keep machine alerts audible.
- **Acceptance.** Start empty, gather starter supplies, equip a pick, switch away and verify mining stops. Split and recombine stock across the pack and hotbar. Load and empty a machine, recover a dropped item, reload and compare totals and wear. Check recipe navigation with missing materials. Verify footsteps independently of machine audio and check both small and normal windows.

## Immediate milestone

The optional [field guide](../README.md#field-guide) follows live supplies and nearby resources from the first hand tool through steam crushing. Its Industry chapter unlocks after double copper and tracks research, the first electric plate, factory checks and accepted coil deliveries. A tracked destination adds a heading and distance to the valley HUD.

[The Workshop Yard](prototype-0.0.1.md) remains the movement and rendering test scene. The [river valley](../README.md#run-the-game) has three resource layouts, an empty starting pack, hand tools and a working [first workshop](../README.md#first-workshop). Use [local saves](../README.md#saving-a-shift) to continue. [Workshop construction](../README.md#build-a-workshop) includes walkable decks, stairs, doors and support checks. Live tests cover dismantling, refunds and restoring a raised machine beside a stair.

The [First Shift replay](../tools/mcp/README.md#first-shift-progression) now runs from an empty pack through the first solar reading on layout 0. One drill moves between copper and iron. A wiremill and a plate crate feed the assembler by belt. The game restarts at five deliveries, accepts the sixth coil and restores the completed order for a second reading.

## Primitive Industry opening

[Decision 022](decisions.md) applies from the first gathering trip. The player starts empty, makes tools and builds a workshop without personal upkeep. Water still feeds the boiler. See [controls and older saves](../README.md#saving-a-shift).

- [x] Remove eating, hunger penalties and food items from play. Keep tool wear and finite seams.
- [x] Preserve resource IDs, placements, existing industrial progress and other bindings. Retire old harvest patches and food stacks during load with a notice. Check the [legacy workshop](../tools/mcp/README.md#legacy-workshop) on a private copy.
- [x] Test all three layouts from an empty pack, with 64 ore per fresh pick batch. Load a zero-hunger save, sprint and build a hearth on a retired patch. Power a bender, collect one steel plate and restore the machine from a save.
- [ ] Verify the same rules and HUD in the public benchmark when it is available.

## Next milestone after the UI and inventory overhaul

Build the [public factory benchmark](../design/09-technology.md#public-factory-benchmark) as the first free Windows release under decision 020. Add frame and simulation measurements, build repeatable factory scenes, then package the standalone run. Use volunteer results to fix bottlenecks and rerun the same scenes before the free playable demo and paid Steam Early Access. Implementation is pending.

## First Early Access release

Early Access is approved. Review [The First Shift](early-access.md) for the approved mid-LV endpoint and proposed machines, research, order and release checks. The [solo scope study](solo-scope.md) separates the internal prototype from the public build. Review [utility rules](../design/utilities.md) in the same workshop. Apply complete placement and optional snap-on upgrades to all machines. Keep the expanded campaign available for later decisions.

## Factory simulation milestone

**In progress.** The [simulation work plan](../design/09-technology.md#factory-simulation-milestone) uses one 20 Hz clock. With at least 160 links, the first utility request each tick indexes incoming water, steam and power links. Smaller layouts keep direct searches. A hot boiler with stored water skips its service pass when no consumer is ready and its tank is full or its intake is disconnected. Demand is checked after belt transfers each tick, including the first tick after a load or edit.

Run `cargo test --locked --release -p solfall_sim --lib scale::measure -- --ignored --exact --nocapture --test-threads=1` from the workspace. Set `SOLFALL_SCALE` to an even crusher count from 2 to 50,000 (default 1,000) and `SOLFALL_SCENE` to `busy` (default), `starved`, `blocked`, `restart`, `cut`, `idle`, `wake` or `all`. Substitute `scale::scan` to compare direct searches under the same scheduler.

Each pair of crushers shares a hot boiler and intake and sends crushed copper down two belts to separate crates. The busy 5,000-crusher scene had 15,001 installed stations, an average of 10,019 working per step including utilities and receiving crates, and 12,500 links. It produced 20,000 units in 520 steps, with 10,000 delivered, 5,000 on belts and 5,000 in trays.

Local Windows x64 release tests used Rust 1.101.0 on a shared Ryzen 7 9700X with 61.4 GiB of usable RAM. The first indexed test binary had SHA-256 prefix `f02e8ad7`. Each figure uses the median of three runs per build at 1,000 and 5,000 crushers, then one run per stress size. Worst step and sampled peak working set use the highest observed value. Timing covers only unpaced steps, excluding setup, edits and checks.

| Busy crushers | Build | Steps/s | Median ms | p95 ms | Worst ms | Peak MiB |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1,000 | `604342b` | 386.38 | 2.17 | 4.49 | 21.09 | 7.8 |
| 1,000 | Indexed | 1,368.15 | 0.55 | 1.37 | 17.29 | 7.9 |
| 5,000 | `604342b` | 18.53 | 53.22 | 68.02 | 141.36 | 19.2 |
| 5,000 | Indexed | 104.81 | 8.72 | 15.06 | 23.54 | 19.5 |
| 10,000 | Indexed stress | 50.21 | 19.40 | 26.84 | 43.27 | 33.7 |
| 25,000 | Indexed stress | 19.04 | 51.91 | 64.23 | 105.78 | 75.0 |
| 50,000 | Indexed stress | 8.48 | 114.62 | 151.04 | 237.55 | 145.1 |

**Standby and restart.** In `idle`, all 4 L tanks are full and no station works. In `blocked` and `starved`, the intakes still refill half-full tanks. After 40 steps, `wake` feeds every idle crusher and `restart` clears every jam. Both report `wake_ns` for step 41 alone. Each crusher works all 480 remaining steps, producing four units and delivering two.

Local release comparison against `6b5cb85` with the same seven scenes. Times in milliseconds show the indexed build → standby build. Each build ran eight times in balanced order. The first three timings are medians of the run medians. The last two columns use the median of the eight step 41 samples.

| Crushers | Busy | Blocked, refilling | Idle | First step after feeding | First step after collection |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.473 → 0.390 | 0.168 → 0.116 | 0.126 → 0.019 | 0.520 → 0.455 | 0.467 → 0.480 |
| 5,000 | 3.011 → 3.431 | 1.018 → 0.879 | 0.833 → 0.131 | 3.322 → 2.997 | 2.746 → 3.717 |

Idle cost fell at both sizes. At 5,000 crushers the busy result changed direction when run alone for eight more runs per build (3.159 → 2.837 ms). Shared-machine timings varied. After collection every crusher resumed on step 41, even though that step took longer in these runs.

At 5,000 crushers the initial indexed p95 exceeded the 10 ms goal. The 25,000 and 50,000 stress runs fell below 20 steps/s. Hold the public benchmark until the UI and [simulation release checks](../design/09-technology.md#simulation-release-checks) pass. Rendered tests on both target PCs remain open.

## Processing and metallurgy

Modular machinery is approved across all tiers. Apply the [construction principles](../design/06-construction.md) to every new machine, utility and transport system.

Option E is approved. Review [the foundry proposal](../design/metallurgy.md) and choose fixed recipes, manual heats or a combination with saved automation.

## Later optional industry

After Early Access, evaluate [industrial agriculture](../design/resource-atlas.md#optional-industrial-agriculture) alongside established chemical routes. Keep the demo, benchmark and campaign completable without it.

## Terrain review

Start with a river valley in the approved low-poly style. Compare a broad floodplain, a coastal shelf and an upland basin using the same workshop footprint. Show what each looks like at eye level and from a ridge.

- Earth has five selectable sizes from 8 to 128 km per side, defaulting to 32 × 32 km. Hybrid biomes are approved. Hybrid ore generation and sustainable HV deep drilling are approved. Review the [resource atlas](../design/resource-atlas.md), especially which destinations need recurring freight.
- Compare a hand-leveled terrace with a raised foundation on the same slope.
- Check that water, stone, lumber and the first ore deposits can be found on foot.
- Leave room for a house, separate workshops, a freight route and a future elevator.

Record the preferred solution in [Life on Earth](../design/01-life-on-earth.md) and [the decision log](decisions.md).

## Later demo goal after the prototypes

Start empty, set up a workshop, double copper with steam, run the first research experiments and produce one electrically pressed plate. The [roadmap](../design/10-roadmap.md) contains the proposed acceptance tests. All timing and performance figures are targets.

## Design review queue

1. Landscape, vegetation, wildlife and ore indicators
2. Character scale, locomotion and equipment
3. Modular construction, materials and factory ratings
4. Machines, transport and operating feedback
5. Weather, lighting, interface and accessibility
6. Off-world industrial sites, the shipyard and departure
