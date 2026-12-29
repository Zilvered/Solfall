# Project status

**Phase** — First Shift 0.0.2a opens on a [title screen](../README.md#run-the-game) with new shifts, recent saves, [backup recovery](../README.md#saving-a-shift) and graphics settings. The valley has playable gathering, [station panels](../README.md#station-panel), [movement controls](../README.md#run-the-game) and [manual saving from the pause menu](../README.md#saving-a-shift). Local binaries stay out of Git.

**Private First Plate demo.** The [Windows package](../README.md#first-plate-demo) uses a separate profile and stops progression at the electric plate. Players can keep building after the trial. The [replays](../tools/mcp/README.md#first-plate-demo) cover the four studies, a stalled press, recovery and continued play. A clean install on another PC, fresh player sessions and distribution through Steam still need verification against the [weekly release plan](early-access.md#weekly-release-plan).

**Friends playtest.** The optional [Machine tour](../README.md#machine-tour-for-friends) has 43 stations covering all 21 types, including working steam machines, split conveyors and two drill lines. [Test the tour](../tools/mcp/README.md#machine-tour) independently from a new First Plate shift. Keep cold-start feedback distinct from feedback after seeing the examples.

## Powered Lines tester pilot

The [offline Windows benchmark](../README.md#powered-lines-benchmark-pilot) and First Shift share the reviewed NanoLize factory simulation. Build `ports-2` uses the integrated Low graphics profile with VSync off. Route `powered-v2` keeps seed 0 and the original section counts, with straight utility lanes clear of neighboring machines on a level deck above the terrain. Keep these results separate from `ports-1`, `clearance-1` and `powered-v1` reports. Each line has five processors, three warmed boilers, two turbines, one crate, five belts, three steam links and two power cables. Testing uses preloaded materials, direct placement and a 110-tick head start. Expected measured production for 50, 250, 1,000 and 5,000 processors is 30, 250, 1,000 and 3,000 coils respectively.

Phase 0 compared the full rewrite and the simulation-only hybrid against d31038e. In four local pairs with 5,000 powered processors, the hybrid took 21.55 ms per step versus 21.20 ms for the original. Production and end states matched. The earlier speedup on simpler smelters did not carry over. The original whole-game rewrite and the experimental conveyor-only change stay separate from the playable game.

In six pairs of Nano Coding trials across two Rust test tasks, all 12 new tests passed and caught 36 injected faults. The skill used 14% fewer output tokens and 20% more uncached input tokens in total. Weekly usage savings remain unproven. Nano Coding stays optional.

The public prerelease uses manual sharing. The [hardware and simulation checks](../design/09-technology.md#public-factory-benchmark), display timing, configurable benchmark graphics and opt-in submission still need verification before a wider release.

## Project identity

**Solfall** is the permanent internal name under [decision 021](decisions.md). The working public title is **Last Light Industries**, with the tagline *Outbuild the Sun.* Both public choices are provisional. Use the [branding plan](../design/09-technology.md#public-branding) for UI and packaging work and [review the name before Steam submission](early-access.md#branding-checkpoint).

The [media launch plan](media-launch.md) proposes channel copy, a four-week gameplay series and a future advertising test.

## Low-end PC support

Our primary performance goal is a playable late-game factory with thousands of active machines on a low-end PC. Use the [5,000-machine target](../design/09-technology.md#factory-scaling-targets) to judge progress as production systems mature. This target still needs validation on real hardware.

Apply [decision 020](decisions.md) from the first workshop onward. For each milestone, play the same factory on both [hardware targets](../design/09-technology.md#low-end-pc-support). Check responsiveness, UI readability and production while walking the line. Record regressions and any untested hardware on the milestone test card. Include the [two-line factory and stress test](early-access.md#release-gates-and-cut-order) in release planning.

The [50-furnace replay](../tools/mcp/README.md#fifty-powered-furnaces) loads a supplied workshop with independent water, steam, power and output belts. The two simulated hours check production and save integrity. The real-time session and hardware targets still need separate testing.

## UI and inventory overhaul

### Workshop playtest changes

**Ready for an owner playtest.** [Decisions 028–030](decisions.md) apply to the whole pass. Have someone who skipped the tutorial play from an empty pack. They should be able to predict what a click will do, recover from a mistake and explain where their items went. The engineering challenge is designing the factory and keeping it supplied.

| # | Change | Playtest check |
| --- | --- | --- |
| 1 | Machine recipes | Open the recipe name at the top, see every applicable recipe and select one directly. Explain research requirements and protect work already underway. |
| 2 | Build shortcuts | Drag a card from B straight onto a highlighted hotbar slot. Cancel outside the bar without spending or assigning. Keep Shift plus number. |
| 3 | Workbench | Show the bench recipes first in a scrollable grid with icons, search, craftable filter, ingredients and output. No Next button. Click Craft for one batch. Shift-click Craft for up to one stack of output, limited by unlocked supplies and complete batches. |
| 4 | Inventory drag | Drag a stack from the first row across occupied slots to the hotbar. Only the destination changes. Preserve deliberate stack distribution, splitting and cancellation. Hover over an item in the pack, hotbar, machine, crafting or build menu to see its name. Keep labels visible near screen edges. In storage show the container above the backpack, support dragging, splitting and Shift-click transfers both ways and hide machine controls. |
| 5 | Quiet objectives | Remove stock-ready announcements from the HUD and tutorial. Keep quantities in the machine panel and guide players toward the next production goal. |
| 6 | Replaceable shortcuts | Drop an iron pick on a hearth shortcut. The pick takes its place with its wear intact. Make clearing visible and protect explicitly locked items. |
| 7 | Components | Graduate from a basic bench to mechanical and engineering benches. Make casings, gears, valves, pistons and electrical parts. Inspect each missing component in B, place a whole machine, recover its parts on dismantle and automate components later. |
| 8 | Background simulation | Save a pause-on-focus-loss option. Check both modes with a running machine and with a panel open. Restore movement and mouse control after Alt-Tab. Preserve manual pause, release held inputs and limit background rendering. |
| 9 | Sound | Hear fire at a working furnace, distinct impacts on wood, stone, iron, coal and soil, and silence on a missed punch. Check repeated contacts and distance falloff. |
| 10 | Construction reach | Aim farther from the nearest face for previews, placement, rotation, movement, removal and connections. Keep ordinary interaction and gathering within arm's reach. |
| 11 | Manual collection | Open the machine and Shift-click or drag its output into the pack. Right-click takes one. Remove Z and bulk collection buttons. Test stale output, occupied slots, cancellation and a split copper pair. |
| 12 | Logistics | Start a directed belt from B or a shortcut. Preview arrows, snap ports, chain sections through turns and slopes, leave a partial line, reconnect, save and recover it. Check cargo at the physical ports and clearance against machines, terrain and other lines. Snap water pipes, steam pipes and power cables to matching input and output sockets. Check rotated machines, occupied ports, diagonal runs and save recovery. |
| 13 | LV milestone | Keep primitive and steam item handling manual. Connect a ported industrial container and a powered LV furnace. Check a drill line, automated component production and the six-coil order. |

**December 28 checks.** Hidden Low replays reached the first steam batch on all three layouts. Two used builds without private gathering. The longer [First Shift replay](../tools/mcp/README.md#first-shift-progression) used private gathering and player-made checkpoints. It reached a powered plate, finished the studies, delivered ore from both drills, reloaded at five coils and recorded the sixth exactly once. A separate stocked fixture exercised LV smelting and assembly. Interrupted saves, an older workshop, protected stacks and both focus settings passed. The [benchmark](../README.md#powered-lines-benchmark-pilot) ran its fixed reference load of 5,000 active machines for 600 measured ticks.

**Still to verify.** Check real window switching, repeated tool impacts and furnace sound in the audible build. Have a new player try the controls without hints. Measure low-end performance on the target PC before quoting a frame rate.

[Decision 027](decisions.md) separates the [field pack](../README.md#field-pack), [crafting](../README.md#crafting) and [build menu](../README.md#first-workshop). Saved building shortcuts share the hotbar with real stacks. The [station panel](../README.md#station-panel) shows the pack, recipe picker, progress and input and output slots for production machines. Storage opens a separate grid above the pack. Right-clicking a bench opens the scrollable crafting grid.

The [field pack](../README.md#field-pack) has counted stacks, real hotbar and offhand slots, tool wear, a searchable catalog and favorites. [Pack checks](../tools/mcp/README.md#field-pack) cover keyboard and pointer transfers within the pack. The [crusher, wiremill and LV bender](../README.md#crusher-wiremill-and-lv-bender) share that grid with their live controls. [Crusher checks](../tools/mcp/README.md#crusher-controls) cover blocked output and steam loss. [Wiremill and bender checks](../tools/mcp/README.md#wiremill-and-bender-controls) cover recipe selection, power use, transfers and pausing across tabs.

The [Advanced Graphics](../design/09-technology.md#advanced-graphics) menu supports individual settings, a 15-second preview and restoring choices after restart. Before handing off to the public factory benchmark, compare runs with one setting changed and complete the [benchmark readiness checks](../design/09-technology.md#graphics-checks-before-the-public-benchmark) on both target PCs.

### Hands-on inventory and tools

Keep the field pack's colors, icons and industrial panels. Give the player direct control over individual stacks, held tools and transfers. Apply [decision 024](decisions.md) to the HUD, storage, machines, input hints and saves together.

- **Hands.** Give the pack five rows of ten slots, a separate ten-slot hotbar and an offhand. Show the selected item in first person. Switching hands or scrolling never opens a menu. Mining, chopping and digging require the appropriate equipped tool. Animate contact, show wear, support stronger tools and replace exhausted equipment from spare stock when enabled. Leave branches, grass and loose stone available by hand.
- **Transfers.** Support picking up, swapping and merging stacks, splitting, placing one, distributing by drag, collecting matching items, moving multiple stacks, wheel transfers, number swaps, offhand swaps and recoverable drops. Keep equipment, locked slots, machine input rules and item counts intact through sorting, quick deposits and reloads.
- **Recipes.** Search all items, including undiscovered inventory entries. Browse production and uses, bookmark items, pin a recipe and inspect the ingredient tree, shortages, batch sizes, duration, machine, power tier and fluid requirements. Fill a compatible process from available stock. Support repeating the previous recipe, crafting the maximum and clearing a selection without losing inputs.
- **Footsteps.** Start quieter, soften attacks, vary successive steps and distinguish natural ground from constructed surfaces. Give footsteps an independent saved volume control down to silence. Keep machine alerts audible.
- **Acceptance.** Start empty, gather starter supplies, equip a pick, switch away and verify mining stops. Split and recombine stock across the pack and hotbar. Load and empty a machine, recover a dropped item, reload and compare totals and wear. Check recipe navigation with missing materials. Verify footsteps independently of machine audio and check both small and normal windows.

## Immediate milestone

The [workshop tutorial](../README.md#field-guide) follows live supplies from the first tool through steam crushing. Taking one finished item or an entire output stack retires the collection lesson in that save. Later stock counts stay in the station. Follow steps moves on without a ready-stock prompt. Players can turn off its prompts in the pause menu. Only a destination chosen with **Track** adds a compass. The field guide's Industry chapter unlocks after double copper and tracks research, the first electric plate, factory checks and accepted coil deliveries.

In the full game, the [research bench](../README.md#station-panel) shows all seven studies, their prerequisites and sample counts. The guide checks water, unlocked fuel and the steel still available for the LV bender. Aiming at a powered machine highlights its supply route. The [machine checks](../tools/mcp/README.md#first-production-and-saves) cover interrupted production and recovery.

[The Workshop Yard](prototype-0.0.1.md) remains the movement and rendering test scene. The [river valley](../README.md#run-the-game) has three resource layouts, an empty starting pack, hand tools and a working [first workshop](../README.md#first-workshop). Use [local saves](../README.md#saving-a-shift) to continue. [Workshop construction](../README.md#build-a-workshop) includes walkable decks, stairs, doors and support checks. Live tests cover dismantling, refunds and restoring a raised machine beside a stair.

The [First Shift replay](../tools/mcp/README.md#first-shift-progression) starts empty on layout 0. Move a drill between copper and iron, belt ore to an LV furnace and supply the assembler from industrial storage. Restart at five deliveries, accept the sixth coil and restore the completed order for a second reading. A [separate replay](../tools/mcp/README.md#two-automated-production-lines) checks the [fully automated route](early-access.md#final-order--the-first-shift) on Valley 1. Both drills feed the line through real ports. The shared boiler serves two turbines in turn. The companion installation tests cover all three valleys with a shared boiler and with two independent boilers. Each layout accounts for ore on the belts, inside machines and delivered to the bench at five and six coils. Repeat these routes with players before release.

Try facing the first boiler the wrong way. Use [Move](../README.md#first-workshop) to turn it before connecting the steam pipe. Try a blocked destination with a working hearth, then move it while paused and confirm that the batch resumes where it left off. Drill claims and connected lines must stay intact.

### Phase 1 playtest

Before sending a playtest to other people, build without `playtest-tools` or `dev-mcp`. Repeat the [crafting and placement checks](../tools/mcp/README.md#field-pack) with normal gathering. Check that binding a building over a worn tool preserves the tool, that a locked slot refuses the change and that reloading restores both hotbar choices and completed lessons. Make a first ingot using the machine panel without world transfer keys.

Try the [workshop batch](../README.md#first-workshop) with eight tool strikes for 16 copper ore, 4 tin ore, 4 iron ore and 8 coal. Reserve one wood and two stone after the basic bench and hearths for the mechanical bench. Run two hearths together, retrofit one and check that the other can smelt the crushed pair. Switch a paused hearth between batches and check the refunded ingredients, unused fuel and output after a reload.

Try reserving your last wood with **L** in the [field pack](../README.md#field-pack). Check the pick and workbench bills, try paying with a different stack and verify the reserved stack stays put. Try a full hotbar and a locked pick. Check that the guidance tells you how to recover. Right-click to take one ingot from a finished batch. Verify the remaining count on the output slot and check that the HUD stays quiet. Keep one ore for crushing.

The [opening route](../README.md#field-guide) now follows missing materials, tool selection, placement and ingot collection. Test the first 30 minutes with a new player. Can they recover from spending the last wood, using the wrong tool, choosing the wrong recipe or pausing the hearth? Check whether they can explain how one ore becomes two ingots after crushing. Keep time to first copper and points of confusion separate from scripted replay results.

The [double copper check](../tools/mcp/README.md#crusher-controls) covers a split pair, a dropped piece under another pile, reloading and resuming a paused hearth. In a playtest, check whether the player understands that the first ingot still counts after they spend it.

## Primitive Industry opening

[Surface seams and deep deposits](../README.md#surface-seams-and-deep-deposits) split the first mining trip from later extraction. In a new valley, try a pick on both sizes of deposit, empty a small seam and find another one. Compare raw and crushed tin, iron and copper. Check that only a matching copper pair advances the opening trial. In the full game, place a drill on an outer bay, reload and dismantle it. Aim at the spire to rebuild in the center, then power it and route the ore by belt. Verify **Infinite** stays visible through production and reload. Check a previously exhausted bed accepts a drill without regrowing the spire.

Inspect both ends of each [connection](../README.md#first-workshop) while a machine runs. The roller deck should meet a real opening. Follow steam and water into the plumbing and a power lead to a fixed box. Rotate the receiving machine and repeat. Check [Audio](../README.md#audio) from the title and pause screens, then restart to verify the saved levels.

Test the [four-wood opening](../README.md#run-the-game) from an empty pack. Follow the HUD without opening J. Build the Workbench, craft a pick, smelt the first ingots, then build the Mechanical bench for steam parts. Check that the prompt changes when a part is made, a tool breaks or a machine loses its supply. Verify that the [crafting grid](../README.md#crafting) and field guide use the same station names. Wear values are doubled for gathering tools with existing damage preserved proportionally.

The [workshop vent check](../tools/mcp/README.md#workshop-vents) covers a low ceiling, a crusher exhaust behind a railing and a reload during a stalled batch. In a playtest, check whether the amber preview and station message help the player find the obstruction, clear it and finish the batch.

[Decision 022](decisions.md) applies from the first gathering trip. The player starts empty, makes tools and builds a workshop without personal upkeep. Water still feeds the boiler. See [controls and older saves](../README.md#saving-a-shift).

- [x] Remove eating, hunger penalties and food items from play. Keep tool wear and finite seams.
- [x] Preserve resource IDs, placements, existing industrial progress and other bindings. Retire old harvest patches and food stacks during load with a notice. Check the [legacy workshop](../tools/mcp/README.md#legacy-workshop) on a private copy.
- [x] Test all three layouts from an empty pack, with private batch gathering enabled. Load a zero-hunger save, sprint and build a hearth on a retired patch. Power a bender, collect one steel plate and restore the machine from a save.
- [ ] Verify the same rules and HUD in the public benchmark when it is available.

## Next milestone after the UI and inventory overhaul

Build the [public factory benchmark](../design/09-technology.md#public-factory-benchmark) as the first free Windows release under decision 020. Add frame and simulation measurements, build repeatable factory scenes, then package the standalone run. Use volunteer results to fix bottlenecks and rerun the same scenes before the free playable demo and paid Steam Early Access. The [Powered Lines pilot](#powered-lines-tester-pilot) covers the first six scenes.

## First Early Access release

The [weekly release plan](early-access.md#weekly-release-plan) targets a free Windows demo on **January 28, 2027** and paid Steam Early Access on **February 25, 2027**. Keep both dates internal until the builds pass their release checks.

Early Access is approved. Review [The First Shift](early-access.md) for the approved mid-LV endpoint and proposed machines, research, order and release checks. The [solo scope study](solo-scope.md) separates the internal prototype from the public build. Review [utility rules](../design/utilities.md) in the same workshop. Apply complete placement and optional snap-on upgrades to all machines. Keep the expanded campaign available for later decisions.

## Factory simulation milestone

**In progress.** The [simulation work plan](../design/09-technology.md#factory-simulation-milestone) uses one 20 Hz clock. With at least 160 links, the first utility request each tick indexes incoming water, steam and power links. Smaller layouts keep direct searches. A hot boiler with stored water can skip its service pass when no consumer is ready and its tank is full or its intake is disconnected. Demand is checked after belt transfers each tick, including the first tick after a load or edit.

### Power and steam results

The routing change saved about 20 ms of each 50 ms tick compared with the published pilot on a Ryzen 7 9700X. The game still advances 20 ticks each second. The new lookup records where utility lines end once per busy tick, then charges steam and power on the exact connections that supplied each job. The table stays bounded by live links even when dismantling has left gaps in station IDs.

Four pairs per comparison alternated which build ran first. Both builds loaded the same starting save in each pair. Each stage simulated 30 seconds. All 5,000 processors worked for 600 ticks, all 5,000 belts carried items and the assemblers made 3,000 coils. Timings are the medians of four run means and four 95th percentiles in release builds, excluding setup and file I/O.

| Starting build | Change | Mean ms per tick | p95 ms per tick |
| --- | --- | ---: | ---: |
| Published pilot `8fe1c08` | Routing only, `674eee5` | 21.66 → 1.28 | 22.88 → 1.54 |
| First Shift `626c278`, already indexed | Integrated simulation | 1.60 → 1.34 | 1.95 → 1.69 |

Within each comparison, all 18 normal and 18 interrupted save snapshots matched byte for byte. The interruption run included pauses, steam and power cuts, a reload, reordering and reconnection. Four additional fullscreen pairs at 1920 × 1080 kept the pilot renderer fixed. Median engine updates per second rose from 105.8 to 251.0 and the slowest 1% from 23.9 to 60.7. These local results measure engine cadence. Displayed frame rates and low-end performance still need testing.

Run `cargo test --locked --release --features benchmark --bin solfall shift::benchmark::tests::powered_5000 -- --ignored --exact --nocapture --test-threads=1` for an unpaced check of the same workload. It verifies production, machine activity, turbine loads and transfers. The [tester pilot](#powered-lines-tester-pilot) runs the rendered version.

### Crusher scale tests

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

At 5,000 crushers the initial indexed p95 exceeded the 10 ms goal. The 25,000 and 50,000 stress runs fell below 20 steps/s. The integrated simulation passed all seven 5,000-crusher scenarios in a later local check, with a busy p95 of 1.92 ms. The [simulation release checks](../design/09-technology.md#simulation-release-checks) and rendered tests on both target PCs remain open.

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
