# Project status

**Phase** — First Shift 0.0.2a opens in the valley with playable gathering, [station panels](../README.md#station-panel) and local saves. Local binaries stay out of Git.

## Before development resumes

**Phase 0 · Pending until the weekly reset.** Complete the [Nanolize trial](../design/10-roadmap.md#nanolize-trial) before starting the UI and simulation overhauls. Decision 023 covers evaluation only.

- [ ] Verify Windows and Codex setup in isolation.
- [ ] Compare one Rust task with and without Nano Coding. Test a separate Nanolize rewrite on a small copy.
- [ ] If the pilot passes, [compare both game builds](../design/10-roadmap.md#phase-0-game-comparison) from the same pinned revision. Check gameplay, frame times, build costs and agent usage.
- [ ] Share the comparison table, reviewed visual evidence and estimated tasks needed to recover the rewrite cost. Document any skipped tests.
- [ ] Record the tested versions, results, missing evidence and adoption decision for each tool here. Restore the original setup for any tool we defer.

## Project identity

**Solfall** is the permanent internal name under [decision 021](decisions.md). The working public title is **Last Light Industries**, with the tagline *Outbuild the Sun.* Both public choices are provisional. Use the [branding plan](../design/09-technology.md#public-branding) for UI and packaging work and [review the name before Steam submission](early-access.md#branding-checkpoint).

## Low-end PC support

Our primary performance goal is a playable late-game factory with thousands of active machines on a low-end PC. Use the [5,000-machine target](../design/09-technology.md#factory-scaling-targets) to judge progress as production systems mature. This target still needs validation on real hardware.

Apply [decision 020](decisions.md) from the first workshop onward. For each milestone, play the same factory on both [hardware targets](../design/09-technology.md#low-end-pc-support). Check responsiveness, UI readability and production while walking the line. Record regressions and any untested hardware on the milestone test card. Include the [two-line factory and stress test](early-access.md#release-gates-and-cut-order) in release planning.

## UI and inventory overhaul

The first [field pack](../README.md#field-pack) pass adds the shared ten-column grid, search, locks, saved shortcuts and recipe pins. [Pack checks](../tools/mcp/README.md#field-pack) cover keyboard and pointer transfers within the pack. The [steam crusher](../README.md#steam-crusher) combines its live controls and the pack. [Crusher checks](../tools/mcp/README.md#crusher-controls) cover stopping, resuming, moving materials, collecting output and losing steam. Other stations retain their existing controls.

Include [Advanced Graphics](../design/09-technology.md#advanced-graphics) in this overhaul. Before handing off to the public factory benchmark, verify that players can change individual settings, restore them after restart and compare runs with one setting changed. Require the [benchmark readiness checks](../design/09-technology.md#graphics-checks-before-the-public-benchmark) on both target PCs. This work is planned.

## Immediate milestone

The optional [field guide](../README.md#field-guide) follows live supplies and nearby resources from the first hand tool through steam crushing. A tracked destination adds a heading and distance to the valley HUD.

[The Workshop Yard](prototype-0.0.1.md) remains the movement and rendering test scene. The [river valley](../README.md#run-the-game) has three resource layouts, an empty starting pack, food, hand tools and a working [first workshop](../README.md#first-workshop). Use [local saves](../README.md#saving-a-shift) to continue. The live opening test reaches copper production. [Workshop construction](../README.md#build-a-workshop) includes walkable decks, stairs, doors and support checks. Live tests cover dismantling, refunds and restoring a raised machine beside a stair. The full six-coil order still needs a complete in-game playthrough.

## Primitive Industry opening

**Planned for the UI overhaul.** The current prototype still includes food. Apply [decision 022](decisions.md) before the public benchmark so the HUD, inventory and performance tests all use the same rules.

- [ ] Remove food drain, eating and its binding, food pickups, hunger warnings, pack icons and guide steps. Remove hunger checks from sprinting and batch gathering. Keep tool wear, resource limits and industrial water use.
- [ ] Retire berry and root nodes without shifting saved resource IDs or blocking building sites. Migrate old saves on a copy. Ignore legacy hunger and retire food stacks with a clear notice. Preserve all other items, bindings, placements, depleted veins and machine progress.
- [ ] Update controls, save tests and MCP replays with the implementation. Run all three valley layouts from an empty pack and reload a legacy save at zero food. Check sprinting, 64-unit gathering with a fresh pick, terrace placement and the first electric plate. Verify the guide, HUD and benchmark have no food prompts or penalties.

## Next milestone after the UI and inventory overhaul

Build the [public factory benchmark](../design/09-technology.md#public-factory-benchmark) as the first free Windows release under decision 020. Add frame and simulation measurements, build repeatable factory scenes, then package the standalone run. Use volunteer results to fix bottlenecks and rerun the same scenes before the free playable demo and paid Steam Early Access. Implementation is pending.

## First Early Access release

Early Access is approved. Review [The First Shift](early-access.md) for the approved mid-LV endpoint and proposed machines, research, order and release checks. The [solo scope study](solo-scope.md) separates the internal prototype from the public build. Review [utility rules](../design/utilities.md) in the same workshop. Apply complete placement and optional snap-on upgrades to all machines. Keep the expanded campaign available for later decisions.

## Factory simulation milestone

**Planned alongside the UI and inventory overhaul.** Use the [simulation work plan](../design/09-technology.md#factory-simulation-milestone) to reduce the cost of running thousands of machines. Hold the public benchmark until both milestones pass their checks. Record [simulation results](../design/09-technology.md#simulation-release-checks) here by build, hardware and workload, including any limits reached.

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
