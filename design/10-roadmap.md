# Volume 10 — Development and validation

### What to prove first

#### Design before development

This book defines an intended experience. It does not authorize a build. First settle the walking scale, construction feel, terrain edits and the amount of physical interaction in a recipe. Choose a single reference valley and sketch its sight lines, service spaces and travel times.

| Design study | Smallest useful example | Question that decides it |
| --- | --- | --- |
| Movement | One 4 m floor, ladder, 2 m doorway, stair and pipe rack | Can a player walk and see clearly without feeling tiny? |
| Placing parts | Boiler, aligned machine, sloping pipe and removable wall | Is the first valid connection obvious before confirmation? |
| Production | One ore, two outputs, one jam | Can an observer explain the blockage without a tutorial? |
| Terrain | River, seam, terrace and bridge | Can a player build an attractive workshop quickly? |
| Scale | One working cell beside many distant copies | Does the same line make exactly the same stock far away? |
| Ark risk | One gantry, corridor, tram and observation platform | Can the ship feel enormous while keeping the cabin personal? |

#### First internal milestone

[Prototype 0.0.1](../planning/prototype-0.0.1.md) tests the first-person camera, movement and collisions in a measured yard. Follow with placement, basic inventory and mining before the integrated demo. No machine needs to operate in 0.0.1.

#### First playable slice

A single valley with a seeded variation. An optional house, a hand bench, a steam line and four required bench projects. Finish with a working turbine, a powered bender and a serialized electric plate. Include a save, restore, automatic journal evidence and separate optional hints. No train, galaxy map, online service or voice actor is needed for this test.

Apply the [opening migration checks](../planning/README.md#primitive-industry-opening) to the existing prototype during the UI overhaul.

#### Nanolize trial

Complete this trial before the UI and factory simulation milestones. Keep the [project review and testing requirements](../AGENTS.md) in force throughout. The trial ends with a decision for each tool, even if neither is suitable.

1. **Check setup.** Review and pin a revision of [NVIDIA's tools](https://github.com/NVlabs/nanolize). Install the Nanolize CLI, Codex plugin and Nano Coding skill in an isolated Windows test environment. Use disposable Git checkouts. Check Python, Git and Codex compatibility, run `nanolize doctor` against the test checkout and verify a small Rust run. Record versions, setup cost and any failures. Keep shared agent settings unchanged.
2. **Compare Nano Coding.** Give two fresh sessions the same small Rust task, such as adding a belt arrival regression test to `solfall_sim`. Use the same starting commit, model, effort, task description and acceptance checks. Enable Nano Coding in only one session. Confirm each test detects the same deliberately introduced timing error and passes on the original code.
3. **Test Nanolize separately.** Extract a small, buildable belt scheduling example and its tests into a disposable repository. Verify the baseline, then try an interactive rewrite. Preserve every behavior and keep unverified code. Check arrival order, blocked outputs and splitter fairness against the original. Enable [performance acceptance](https://nvlabs.github.io/nanolize/doc/guides/performance/) and record which comparisons actually ran. Mark missing benchmarks as unmeasured.
4. **Review the pilot.** Record available token counts, elapsed time, build time, retries and reviewer corrections through final verification. Repeat promising Nano Coding results on a second task. Proceed to the [game comparison](#phase-0-game-comparison) if the Nanolize example preserves behavior, passes review and shows a measurable benefit. Estimate the remaining usage needed for the rewrite and both test runs first. If the pilot fails or the budget cannot cover verification, record why and defer the rewrite.
5. **Decide independently.** Recommend a tool only if results show a repeatable benefit, readable code and no observed regressions. Defer it if checks fail or evidence is inconclusive. Record the decision in [project status](../planning/README.md#before-development-resumes). Keep trial changes off main. Any later adoption follows the normal PR, independent review, Rust and Bevy MCP checks.

#### Phase 0 game comparison

After the weekly reset, use the current playable game at `d31038ecb8096b9d9eda5171632f993f445d2885` for both versions. Keep **A** untouched in a detached worktree. Create **B** from the same commit on `experiment/nanolize` in a separate worktree. Run Nanolize only on B's game code. Preserve all capabilities, including unverified ones. Freeze the original tests, test inputs, assets, dependencies and build settings for comparison. Keep separate build outputs, saves and captures. Record both revisions, executable hashes and tool versions.

| Compare | How to measure |
| --- | --- |
| Source and builds | Count Rust lines and source tokens over the same paths with one tokenizer. Compare clean builds, incremental builds after the same small edit, executable size and time to first controllable frame. |
| Gameplay | Run the original Rust checks and [Bevy MCP replays](../tools/mcp/README.md) on both. Gather, craft, build the workshop, run machines, save and reload. Compare test counts, failures, inventories, production totals and progress at equal ticks. Load copies of the same original save in both builds. |
| Visuals | Capture matching checkpoints and a short side-by-side gameplay clip. Review for missing objects, HUD changes and animation errors. Keep captures out of Git and separate from timed runs. |
| Runtime | Use a real-time camera route on the same PC, graphics settings, resolution, frame cap and VSync. Fixed-step MCP replays cannot measure FPS. Record average FPS, 1% lows, frame times, RAM, CPU and GPU usage, simulation step time and steps per second. |
| Agent work | Give fresh sessions identical tasks on disposable copies of A and B. Try a recipe addition, inventory change, seeded bug fix and graphics option. Reset between tasks. Match model, effort, tools and prompts. Keep Nano Coding disabled on both to isolate the rewrite. Count tokens, time, retries, defects and review fixes through acceptance. |

Run one build at a time. Alternate A and B with matched warm-ups and cache conditions. Repeat timings at least three times per build. Report medians and ranges in an A/B table with absolute and percentage differences where meaningful. Flag missing metrics, noise and regressions. Treat local results as specific to this PC. Repeat scaling tests when the [larger factories](09-technology.md#simulation-release-checks) exist.

Report one-time rewrite and verification usage separately. Divide that cost by average savings per accepted task in the same units and round up to estimate break-even. If savings are zero or negative, report no break-even. If usage data is missing, leave the estimate unknown. Source token counts alone cannot establish weekly allowance savings. Keep B experimental pending independent review and a separate adoption decision.

#### Before the public benchmark

Run two milestones in parallel. The UI and inventory overhaul delivers the controls and performance displays. The [factory simulation milestone](09-technology.md#factory-simulation-milestone) delivers repeatable workloads and verifies production with graphics disabled and enabled. Use the same factories for both. Release the public benchmark only after both milestones pass, including the [simulation release checks](09-technology.md#simulation-release-checks).

#### Stop rule

If walking, placement and the first ore cycle are frustrating, keep improving those before adding voltage grades. A bundle of recipes cannot rescue a factory floor that feels bad to use.

#### Public release order

After the UI and inventory overhaul, release the free [factory benchmark](09-technology.md#public-factory-benchmark) first. Use community hardware results to tune performance before the free first-plate demo.

The release strategy is staged Early Access on Earth. [The First Shift](../planning/early-access.md) has an approved automated LV endpoint after the first-plate demo. An instrument order is the proposed final test. Campaign chapter numbers below do not prescribe public version numbers.

### Long-term campaign ladder

Review the [solo development scope](../planning/solo-scope.md) before choosing a release endpoint. These chapter labels describe the extended design. They do not set the minimum scope of a first release.

| Release | Scope | Exit test |
| --- | --- | --- |
| 0.1 | Primitive Industry and Steam | Start empty on three seeds. Double copper, research mechanics, make primitive steel and power the first bender. |
| 0.2 | LV and research | Automate red and green packs. Research survives restarts and a missing reagent gives a useful error. |
| 0.3 | MV and specialization | Test each basic check. Earn five stars with ordinary improvements, then swap in optional amenities. Verify district counts and stock terminal orders. |
| 0.4 | HV and energy | Unlock EV with conventional fuel and with fission. Verify renewable deposit depletion floors. |
| 0.5 | EV and first flight | Make first tungsten steel, land on the Moon and return with science records. |
| 0.6 | IV and colonies | Run a Mars supply line unattended. Disconnect during transit, then verify inventory. |
| 0.7 | LuV and fusion | Reach a net power surplus with cooling supplied. Grow a crystal in orbit. |
| 0.8 | ZPM and discovery | Ride the elevator, deliver cargo, forecast solar instability and authorize Exodus. |
| 0.9 | UV and preservation | Build the vault, count real discoveries and confirm early archive deposits survive upgrades. |
| 0.10–0.12 | UHV, UEV and UIV | Recover the historic records, lock Caelus, commission the shipyard and place the first beam. |
| 0.13–0.15 | UXV, OpV and MAX | Fit the ship, pass every certificate and exercise launch, retry and replay. |
| 1.0 | Complete campaign | Play from the first tool to credits without agriculture on a release candidate with tested save migration and recovery. |

#### Release numbers are scope labels

Do not infer a delivery date from this sequence. A full campaign with editable landscapes, detailed industrial systems and a walkable capital ship is a substantial production effort. A realistic first goal for a small team is a polished workshop game that can expand safely.

#### Three useful stopping points

Steam through LV proves a self-contained valley. Through HV proves regional logistics, buildings and a sustainable resource loop. Through IV proves a second world, recurring freight and persistence. Each should leave the player with a functioning sandbox, a clear milestone and a save that can migrate.

#### What to defer

Public servers, scripting support, inhabited cities, combat systems, fully physical oceans, destructible orbital mechanics and continuous interplanetary flight are outside the initial production commitment. Preserve room for independent tools, photo mode and community plans. Keep every campaign gate solvable by one offline player.

### Playtest card • the first plate

| Measure | Decision rule |
| --- | --- |
| Time to crusher | 15–30 active minutes. Log separately any time spent building a home. Identify the specific slowest task on every seed. |
| Seed outlier | If finding tin dominates, fix availability before changing recipes. |
| Vein extraction | Verify the 64-unit limit on a vein of 65 pieces. Check tool wear and remaining ore. Compare time to first steam on matched seeds with group extraction on and off. |
| Time to LV | 90–150 minutes. Review firebrick, rubber and first conductive graphite access separately. |
| Research burden | Target 5–10 minutes added to Steam. Confirm the five batches fund all mandatory projects. |
| Player mistakes | Deliberately stop water, fuel and output. Each state must show a recoverable action. |
| Persistence | Reload mid-project, then reconnect another team member. Verify the same ledger and one reward. |

#### Run three different starts

One tester takes the nearest resources, another builds a home first, and a third starts beside the least convenient valid terrain. Record first tool, first copper ore, first tin, first bronze, first pipe, double copper, first experiment and first electric plate. Ask for the precise moment each player stopped knowing what to do.

#### Deliberate mistakes

Spend the reserved copper. Place the boiler facing the wrong direction. Try a full output, missing water and a blocked exhaust. Put the science packs in separate pockets. Close the bench before starting, then during research. Reload during a partially completed batch. Credit only the two real test ingots and the completed timer.

#### Opening acceptance

Show a usable next action in every fault state. Reveal no solution until asked. Keep the first pump optional. Deliver a working electric plate in 90–150 active minutes. Replace one failed early tool with raw local materials. Finish without farming, a kill, trade, random chest, specialized building or second player.

### Playtest card • the district

| Trial | Expected behavior |
| --- | --- |
| Basic workshop | Pass enclosure, size, lighting, entrance and equipment checks. The first star grants 3% speed at HV. |
| Fault isolation | Block access, lower lighting past the threshold and breach the roof in separate trials. Highlight each failed check. The next cycle takes 400 ticks. |
| Repair and reload | Restore the room, reload the world and confirm bonuses return exactly once. Opening a recognized door keeps the boundary intact. |
| Ordinary five-star room | Light 95% of the floor, reach every service point, provide a second exit and match at least 75% of production machines. Expect 348 ticks at 15%. |
| Optional upgrades | Replace the second entrance with a linked control room while retaining one usable exit. Keep five stars. Extra terminals add no points. |
| District count | Six buildings give four additional speed points. At five stars the recipe takes 337 ticks. Connect a covered trench and verify the count stays six. |
| One roof | Connect the buildings into one structure. Keep room ratings and remove the separate-building speed gain. |
| Machine ownership | Overlap two controllers and add one off-specialty machine. Neither double bonuses nor unrelated boosts may appear. |

#### Opposite layouts, identical output goal

Use the same 400-step recipe, energy supply, lane count and overclock. Record input energy, actual cycle duration, measured room volume, specializations and boundary changes. Compare the one-roof layout with six separate buildings, then remove every controller. All layouts must still be able to commission the next technology.

#### Stress the awkward cases

Build a hillside laboratory against a retaining wall. Route an overhead pipe through a fitted collar. Leave an exterior door open. Put a bridge above a road. Let two co-op players move controllers at the same instant. Copy a high-rated blueprint into an empty lot. No star can exist before the required equipment is installed.

#### Costs and limits

Report pending scans, work per step and elapsed time to a stable result. A one-panel change should never rescan the entire planet. If a pathological room exceeds the survey budget, request a smaller survey or resumable scan and retain normal machine operation.

### How to keep an 800-hour save safe

#### Balance review at every promotion

Trace the required outputs back through science, ingredients, startup power, replacement tooling, transport, fuel, coolant, processing losses and competing orders. Subtract credited stock once. Test one ordinary line with no district rating. If a solved process creates long idle time, adjust batch size or unlock better handling before raising machine counts.

| Failure to test | Expected recovery |
| --- | --- |
| Power cuts mid-experiment | Same remaining work and committed samples on restart. |
| A train unloads during save | One receipt or the original sealed payload. |
| A distant mine empties | Exact extraction history, no negative stock and a relocation pin. |
| Old recipe disappears | Migrate to a declared substitute or refund with a visible log. |
| Optional Earth Shield skipped | Same navigation and completion eligibility. |
| A home or old boiler is missing | A dated memory or an honest alternate shot. |
| Launch fails at zero | One intact checkpoint with a playable world. |
| Credits replayed | Same completion record and no new rewards. |

#### Campaign accounting

Record active play separately from idle, creative building and pause. The original 800-hour model enters MAX at 760. Test the short path and the builder path. A high hours figure is useful only if the weeks are full of decisions. Compress repetition before cutting useful projects.

#### Before declaring a tier ready

A new player can make the first sample using earlier technology. The handbook identifies the actual prerequisite. Every required input has a reliable supply route. Alternative power sources work. The first dependent machine accepts the output. A fresh save and an upgraded save both survive a restart.

### The next planning session

#### Recommended defaults awaiting a design decision

| Question | Working proposal | Reason to reconsider |
| --- | --- | --- |
| How much earth should the player move by hand? | Compare leveling a small pad with building a raised foundation. | Revisit tool speed if preparing a site delays first steam. |
| How do I build? | First-person snapping with free trim and a survey view. | A frequent need to fly suggests poor sight lines or scale. |
| What kind of world? | Seeded Earth, handcrafted story sites and regional planetary landings. | A repeated starting landscape would weaken ownership. |
| What happens if I fail? | Local repair and reliable checkpoints. | A separate challenge preset can serve experienced players. |
| How much walking? | Walk the first routes, then automate commutes. | Keep journeys that reveal new information. |
| How much control over time? | Pause solo, accelerate certified trials and never decay the Sun offline. | Co-op needs a clear agreement on global time. |
| When does the plan become production? | Only after a separate go-ahead. | Choose the smallest first test before committing to an engine release. |

#### Campaign commitments

The first bronze workshop grows into a campaign of sixteen chapters, fifteen science families and sixteen megaprojects. Industrial milestones, optional factory districts and the Solar Prediction Project lead to ECA-148. The campaign ends when the ship leaves Sol.

#### The measure of success

Ask a player who built the entire ship what they want to look at before they go. If they ask for one more trip down to the river, the game has earned its ending.

> Solfall • Standalone planning edition 01. All machine names, dimensions, quantities, budgets and timing remain subject to playtesting.
