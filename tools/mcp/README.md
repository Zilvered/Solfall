# Hidden gameplay checks

Use a Windows x64 development checkout with Node.js 20 or later, Cargo and MSVC. The runner launches [Bevy BRP MCP](https://github.com/natepiano/bevy_brp) over stdio and calls its `brp_execute` tool. Pin 0.1.4 for Bevy 0.16.1. Install once in the ignored scratch directory.

```powershell
cargo install bevy_brp_mcp --version 0.1.4 --locked --root .\scratch\ea\mcp
```

From the same checkout, build and run both commands after changing game code. Build the development executable last, since an ordinary build replaces it.

```powershell
cargo build --locked --profile prototype --features dev-mcp,playtest-tools
if ($LASTEXITCODE) { throw "Build failed" }
node tools/bevy-mcp.mjs
```

Run `node tools/mcp/start-shift.mjs --720` for the title screen. Use `--small` for 800 × 500. The replay uses three temporary profiles to check a fresh start, graphics, world input blocking, two saves, Continue, occupied slots and recovery from a truncated primary. It copies only its own test data between runs. Ordinary MCP launches skip the title and start directly in the requested world.

Run `node tools/mcp/movement-keys.mjs --small` and repeat with `--720`. Check reserved keys and duplicate bindings, cancel an edit, save an arrow layout and test movement after a world reload and a restart. Confirm that inventory navigation leaves the player in place and restore the defaults.

Run `node tools/mcp/pause-save.mjs --small` and repeat with `--720`. Use the pause menu in a temporary valley to save, decline both warnings, replace a manual save, load it and detect a file added from outside the menu. The script checks held input, rapid clicks and focus changes while the factory is stopped. The exit decisions are exercised separately by the Rust tests. For a manual check, choose **Save and quit** on a spare slot, relaunch and check **Continue** restores the workshop.

### Faster edit and test cycle on Windows

From the worktree root on Windows x64 with Rust MSVC, use [the optional Cargo alias](../../.cargo/config.toml) for repeated gameplay checks.

```powershell
cargo mcp-win
if ($LASTEXITCODE) { throw "Build failed" }
node tools/bevy-mcp.mjs
```

This uses Rust’s bundled LLD linker and skips optimization of the Solfall executable. Bevy keeps its normal prototype settings. Each worktree writes to its own `target` directory, even if `CARGO_TARGET_DIR` points elsewhere. Keep `SOLFALL_EXE` unset for this workflow so the runner checks the local executable. Reusing a final target across checkouts risks testing stale code.

The first build and switches between build modes may still take time. Use the full development build above for final gameplay verification or if your toolchain lacks LLD. Use a normal prototype build for timing and distribution. All three commands write `target/prototype/solfall.exe` with the default Cargo settings.

## Results and artifacts

The first run uses low graphics. For graphics changes, also run `node tools/bevy-mcp.mjs --default-graphics`. Use `SOLFALL_BEVY_MCP` to share an installed bridge between worktrees, and `SOLFALL_EXE` to point to an independently built development candidate. Supply absolute paths to the executables. Only use a freshly compiled Solfall dev build. The runner refuses binaries missing the token marker.

Each run uses its own directory in `captures/mcp-*`. The yard scenario saves `yard.json` with the executable SHA-256 and checkpoints, a PNG from Bevy, and `test.log`. A failed assertion exits nonzero. Keep these artifacts out of Git. The test checks hidden mode, anti-aliasing, the one-metre jump, sprint timing, reset, camera pan, raw mouse input, diagnostics, pause and held keys on resume. It checks game state with a fixed timestep, so it cannot measure display smoothness or frame rates.

## Audio

Run `node tools/mcp/audio-settings.mjs --small` at 800×500 or use `--720` for 1280×720. Inspect all six sliders. Verify drag, keyboard edits, cancel, quick footsteps, mute, restart and reset. The hidden game uses its own profile and stays silent. The mixer tests check gain without opening an audio device.

## Advanced graphics

Run `node tools/mcp/graphics.mjs --720` and repeat with `--small` for 1280×720 and 800×500. Omitting both sizes uses 960×540. The script starts in Low, builds a workbench, saws planks and uses virtual keys and in-game touch events to operate the pause menu. It checks the camera, light, shadow maps, valley batches, preview timeout, saved Custom choices, a temporary Low override and a damaged copy. Each restart uses the same executable and a fresh test directory.

Review the files listed in each private `graphics.json`. Check text and buttons on the pause, editor, disabled and confirmation screens. Compare `sun` and `noSun` for a shadow cast by the workbench onto bare ground. Verify the player position and inventory are unchanged after confirmation and production resumes. These checks observe Bevy's requested presentation mode. Frame pacing and monitor synchronization require a separate real-time check.

## Valley traversal

For a valley check, run `node tools/mcp/valley.mjs 0` and repeat with 1 and 2. Each run checks the nearest copper vein, crosses the mill site, jumps, resets, wades through the shallow ford and reaches the east bank. Compare the start, water and pause screenshots with the recorded positions in `valley.json`.

## Field pack

Run `node tools/mcp/crafting.mjs --private` after the development build above. Check that inventory keys spend nothing, a locked ingredient blocks quick craft and All, and the Craft button equips a pick after unlocking. A Workbench in reach enables tools and planks. Bronze pipe still requires a Mechanical bench. Walk away and verify plank crafting is blocked until returning. After spending the last affordable pick, confirm the filtered grid removes it and a second click cannot craft another tool by mistake. Check scrolling, search, pinning, repeat, limited Shift-click and closing. To verify the gathering rules in a public playtest, build with `cargo build --locked --profile prototype --features dev-mcp` alone and run `node tools/mcp/crafting.mjs` without the flag. G must give nothing when aiming at a branch. Rebuild with both features before tests that gather whole batches. Neither test executable is for distribution.

Run `node tools/mcp/build-menu.mjs` for card-to-hotbar drag, cancelled drops, keyboard assignment, repeating a binding, clearing by right-click or Ctrl+number, persistence, wheel selection and paid placement. A locked stack must allow a preview but prevent payment until unlocked. Both this and the crafting replay also support `$env:SOLFALL_MCP_SMALL = "1"`.

Run `node tools/mcp/station-keys.mjs` to build a hearth and leave the mouse over a stack. Check that 2 opens Inventory and R changes the recipe, both without moving items. Shift + number moves a stack to the hotbar. Repeat with `--small` or `--720` to check the station hints.

Run `node tools/mcp/pack.mjs` to test direct drags over occupied slots, intentional distribution, replacing and clearing build shortcuts, locks, hover swaps, matching collection, wheel transfers, the offhand, recipe search, favorites and pins. In the same session split, move and recover stored items. Check the chest layout survives a reload, including gaps. Repeat with `$env:SOLFALL_MCP_SMALL = "1"` in PowerShell to check the minimum window. A second private launch simulates an interrupted save. Cancel recovery once, verify the backup is unchanged, then restore the split chest stacks.

Run `node tools/mcp/hands.mjs` at the standard test size. Inspect the pick in both hands, the forward point at impact and the sleeve on the axe and shovel. Check equipped tool requirements, middle-click selection without mining, changing slots while mining, drop recovery across reload, dragging a worn pick over a hearth shortcut, closing a panel over a seam and the saved footstep volume. This replay passes only settings to a second private launch. Hidden runs never open a sound device.

Run `node tools/mcp/field-hud.mjs` and repeat with `--small` for the workshop HUD. Inspect the private screenshots for equipped stock, wear, recipe shortages, objective and F3 clearance. The replay mines through one pick, restores it with 320 uses left, selects an empty hand and checks placement, panel and menu priority. It also switches from a workbench pin to Follow steps, loads a hearth, pauses and resumes smelting and checks the ingot counter after collection. Check the hearth images for rated output, progress and pause state with no compass. The replay Shift-clicks the first output, then checks that later stock stays off the HUD and the lesson stays complete.

Run `node tools/mcp/tutorial.mjs` and repeat with `--small`. Check the text-only steps, pause switch, hidden objective and starter tip, and manual compass. The replay carries only settings to a fresh launch, gathers wood with the tutorial off and resumes from the current supplies.

The existing `step` request also accepts `pointer: [x, y]` in normalized window coordinates from the top left. Include `left: true`, `right: true` or `middle: true` on every held step. Set `wheel` to 1 or −1 for a single detent. `Ctrl` can be combined with other virtual keys. Omitting the button releases it at the last position. For a search field, send up to 64 bytes of printable UTF-8 with `text`. Set `background: true` for virtual focus loss. The next ordinary step restores focus. Neither operation sends desktop input. The hidden test client clears the virtual cursor before the window backend runs.

### Focused workshop checks

The next four scenarios start with a fresh save in a private test directory. [The fixture](progress/industrial.mjs) supplies stock and research. Treat these as control and simulation checks. Use the [empty-pack replay](#first-production-and-saves) to check progression.

| Run with `node tools/mcp/` followed by | Check |
| --- | --- |
| `workbench-stack.mjs` | Right-click or I opens the grid. Shift-click makes one tool or at most 64 planks. Check partial batches against the remaining wood. |
| `focus-menu.mjs` | Swing at empty air, open a running hearth and simulate focus loss in each mode. Confirm stopped and advancing progress, movement after closing, manual pause through background clicks and persistence in a second process. Also Alt-Tab manually on Windows to check native focus and capture. |
| `utility-ports.mjs` | Inspect bare fittings, the steam preview and a diagonal LV cable on a rotated receiver. Check both socket positions, incompatible services, occupied ports, cost and reload after recovery. |
| `conveyor-placement.mjs` | Check 14 m placement, manual-only machines, a reversed connection, post and cargo recovery, an obstructed span and a raised crossing. Inspect the preview and delivery screenshots. |
| `industrial-furnace.mjs` | Supply a boiler and turbine and run two belts through an LV electric furnace. Cut power during smelting and reload. Compare all four items against the storage grid and transfer counters. Replace the furnace with an assembler, scroll to the last recipe and automate a bronze gear. |

## First production and saves

Run `node tools/mcp/hearth-refund.mjs` in the full game. Starting with supplied materials, change the charcoal recipe to copper and confirm wood comes back instead of burning. Try a switch mid-smelt, then pause between batches, switch to tin and verify the ore, unused coal and finished ingot are in visible pack slots before and after reloading.

Run `node tools/mcp/first-batch.mjs 0` from an empty valley. With only `dev-mcp` enabled it gathers the starter materials four at a time. The private build can gather these in batches. Both builds mine 16 copper, 4 tin, 4 iron and 8 coal in eight swings. Check the first hearth panel for 12 ore loaded, four ore left in the pack and 11 ingots left after taking one. Repeat with layouts 1 and 2. On layout 2, confirm a wood pile blocks the first mechanical bench site without spending materials and the opposite bay works.

The replay checks repeated and paused loads, runs parallel hearths and casts 16 bronze. Make a mechanical bench, casings, gears and a valve. Check the refused retrofit with a locked casing. The original hearth should still be visible under a red marker. After installing the boiler and crusher, check that the HUD names Bronze pipe at the Mechanical bench. It should offer X and E only when enough sections are available, then name Crush copper after connection. Collecting both ingots opens the Industry chapter. Repeat with layout 1 or 2 and optionally `--small`.

Run `node tools/mcp/guide.mjs` to start with an empty pack, follow the field guide to supplies, place a Workbench and craft a Stone pick there. The scenario also checks switching between Follow steps and a manual pin, panel focus, depleted nodes, station tracking and restoring a save. Compare the private captures listed in `guide.json` with their recorded costs and targets.

Add `--small` to assert 800×500 PNG dimensions or `--default-graphics` to check the normal rendering preset. The small-window option sets `SOLFALL_MCP_SMALL=1` for the development client only.

Run `node tools/mcp/steam-guide.mjs` with the private playtest tools. Starting from supplied stock, track the river, fill a pail, add water, lock and unlock coal, then fire the boiler. Connect the crusher with the supplied pipe. The pack is out of ore, so the HUD and J should direct the player to fresh copper. Run `node tools/mcp/plate-supply.mjs` to check a missing cable, missing steam pipe and a turbine paused partway through a press cycle. Repair each fault and collect exactly one plate. Both tests use temporary worlds.

Run `node tools/mcp/research-desk.mjs <opening.sav>` with the [opening checkpoint](#first-shift-progression). Verify the seven study choices, sample returns, repeated Start clicks, Enter to pause and resume, completion, missing requirements, hints and tab changes.

Run `node tools/mcp/research-locks.mjs <opening.sav>` with the checkpoint from [First Shift progression](#first-shift-progression). Cancel the active study, lock its four samples and verify that Fill both leaves them in the pack. Unlock the stack and load all four.

Run `node tools/mcp/industry-guide.mjs <electric.sav> --small` with the plate checkpoint from [First Shift progression](#first-shift-progression). The guide opens on Material Handling. Check the costs, the workbench pin and the return to the Workshop chapter in `industry-guide.json` and its screenshots. Omit `--small` for the standard window.

For the remaining checks, [the coil-order replay](https://github.com/Zilvered/Solfall/pull/55) provides three more checkpoints. Append the paths to `automation.sav`, `five.sav` and `complete.sav` in that order after `electric.sav`. You can stop after any checkpoint. With all four, the test also verifies the factory checks, the sixth delivery while reading the guide and the completed order after loading. Use the original checkpoint names.

Inspect captures for clipped text, overlap and compass visibility. The `guide.visible` flag means the compass is eligible to draw. The renderer hides it during F3 diagnostics or if both positions would cover machine status plates.

Run `node tools/mcp/copy.mjs` to gather one stone batch, rotate a hearth and set it to tin. The test copies the paused machine, checks a blocked attempt, places two paid copies with different orientations and reloads the row while a preview is open. Compare `copy.json` and its two screenshots.

Run `node tools/mcp/move.mjs` to build a workshop from scratch, try moving a live hearth onto the bench, cancel and rotate it in place. It then moves the paused machine across the workshop and reloads during another preview. Check the original station ID, inventory, batch progress and two finished ingots. Repeat with `--small` to check the shortcut labels at 800×500.

Run `node tools/mcp/console.mjs` on low graphics to build a workbench, open its panel, verify that movement and reset are blocked, and recover from a wood shortage. Check W for Workbench tools, M for Mechanical bench parts and G for Engineering bench recipes. The replay also checks missing bench feedback, plank yield, dismantling refund and switching between hearth tabs. Inspect the missing cost, completed craft and return to the world. A manual hearth has no Routes tab. Pressing X should explain that it has no ports.

Run `node tools/mcp/gather.mjs 0` and repeat with 1 and 2. Each run starts with an empty pack. Check the prompt to build a Workbench, spend the first four wood on it, then gather supplies for a Stone pick. Sprint to the local copper seam and mine 64 units. Check that a left-click then raises stock to 68 and wear to 65 and that the screenshots have no hunger bar. Omitting the layout selects 0.

Run `node tools/mcp/mill.mjs` to make a pick at a Workbench, mine copper and coal, craft planks and paper, dismantle and replace the bench, then build and run a hearth. The test pauses a batch, saves to the private test slot, dismantles the machine and reloads before finishing and collecting an ingot. The private `mill.json` contains the executable hash, inventory, station and save checkpoints. Inspect the sibling PNGs to compare the placement preview, missing-input state, running rate and completed output.

### Legacy workshop

Run `node tools/mcp/legacy.mjs "<zero-food.sav>"` with a private 0.0.2a test checkpoint. Start with the layout 0 mill replay's paused hearth save in the old build. Leave the machines and tools alone, gather berries and roots by hand, sprint until hunger reaches zero, reset with R and save to a separate test slot. The replay expects the original mill inventory plus the old food stacks, pick wear 128 and the hearth paused at 31%.

The replay copies that checkpoint into its own directory. Check that 128 wear becomes 256 on the longer-lasting pick, preserving its remaining fraction. Check for the removal notice, resumed smelting, placement on the old berry patch, a 10 m sprint, pick replacement and a fresh batch of copper. Keep the resulting `migrated.sav`, screenshots and `progress.json` private.

## Temporary workshop setup

Run `node tools/mcp/field-kit.mjs 0` with the development build above. Repeat with `1` or `2` for the other valleys. The player starts empty, builds a Workbench, crafts two picks and a hammer, then brings back 64 each of copper ore, coal, iron ore and tin ore. Run `node tools/mcp/field-kit.mjs recovery` to break the last pick, chip stone by hand, make a replacement and check that its last private batch takes only 31 stone before the tool breaks. Each replay records `field-kit.json` and screenshots under its own capture directory.

For a follow-on test, import `stockWorkshop` from [field-kit.mjs](field-kit.mjs) and call `await stockWorkshop(game, layout)` inside a fresh `withGame` callback with the same layout. It returns the live state at the terrace with raw mouse input and no menu open. Reuse the paid Workbench at `(-4, 0)`. The player has two wood and two picks. The equipped pick has 256 wear and 128 uses left. The spare is fresh. Only virtual controls are used. Remove this helper and its callers when the development scenarios retire.

## Deposits and physical connections

- Run `node tools/mcp/deposits.mjs` with the full game and private gathering enabled. It exhausts the small seam, tries a pick on the deep one, saves and restores a drill on a diagonal bay, then targets the spire to install a powered drill in the center. The replay checks that ore reaches storage by belt, the saved deep reserve stays infinite and the spire returns after dismantling. Without private gathering the first swing must give four copper ore and spend one use. Use `--first-plate-demo` with the demo client to check the hand-mining explanation without building a drill.
- Run `node tools/mcp/crush-ores.mjs` to compare raw and crushed tin and iron at the hearth. The copper trial must stay incomplete across a reload.
- Run `node tools/mcp/port-tour.mjs` for the bender, storage and shore fittings. Inspect the rollers on both sides, the fixed electrical mount and the pipe entering the pump. `utility-ports.mjs` checks incompatible and occupied sockets, alignment and reload. `industrial-furnace.mjs` exercises a working furnace between two storage units.

These focused tests use temporary stock. Use the [demo campaign](#first-plate-demo) for the earned route.

## Construction checks

Use `node tools/mcp/build-site.mjs` to start empty, saw planks and build a foundation and roll-up door. The scenario checks rejected purchases, exact refunds, saving an open door, restoring it and walking through the opening. See `build-site.json` and the three local captures.

Use `node tools/mcp/raised-deck.mjs` to put a hearth on a one-metre foundation, attach stairs, remove the equipment and restore the saved site. The scenario checks the exact deck height, material balances and refusal to remove a support that is still in use. See `raised-deck.json` and the side view.

## Steam workshop playtest

Run `node tools/mcp/steam.mjs` with the development build. It gathers the stock above, runs two hearths, fills a pail at the river, casts bronze and pipes steam to a crusher. The boiler warms up for two simulated minutes. The run checks that one ore yields two ingots, writes `steam.json` and records three manual slots under its own `captures/mcp-*/saves` folder.

For a short hands-on test, copy only the three `manual-*.sav` files from that run to a new `Playtest/Solfall/saves` folder beside a matching **ordinary** game executable. Leave the normal game saves untouched. In PowerShell 7.4 or newer, run `./tools/mcp/play-workshop.ps1 -Game ./target/prototype/solfall.exe` with the path to that executable. The game keeps progress in this separate profile.

Press F9 to load the operating crusher. Right-click it and Shift-click the output. Close the panel, turn to the brick hearth behind you and open it the same way. Select the crushed copper recipe, add both pieces and collect the two ingots after ten seconds. For two working hearths press F7 once before loading, or twice for a stocked pack and the starter Workbench.

### Crusher controls

Set `$env:SOLFALL_CRUSHER_SAVE` to the full path of `captures/mcp-*/saves/manual-1.sav` from the layout 1 steam replay and run `node tools/mcp/station-slots.mjs` at the default test size. It opens a private copy, checks that Z does nothing, cancels an output drag and takes the crusher output, interrupts a Shift-drag with the recipe list and confirms hover never loads ore, checks that locked ore stays in the pack, unlocks and loads it, returns fuel, checks active batch protection, supplies the boiler and chooses hearth recipes by name and crafts a tool at the workbench.

Run the [steam workshop playtest](#steam-workshop-playtest) and replace the example directory below with the test directory it prints. The replay copies that game-generated checkpoint into a new hidden session. Use the test copy only.

~~~powershell
$env:SOLFALL_CRUSHER_SAVE = "captures/mcp-EXAMPLE/saves/manual-1.sav"
node tools/mcp/crusher.mjs
node tools/mcp/crusher.mjs --full-output
node tools/mcp/copper-receipt.mjs
~~~

The copper receipt replay separates the two pieces, drops one under another pile, collects the first ingot, saves and reloads. Check the **1/2** message, the guide destination, recovery of both piles, the paused hearth and the research unlock. Reloading a second time should leave research unlocked without repeating the notice.

The short replay loads one ore, checks a rejected recipe change during a batch, pauses, inspects the other tabs and collects two crushed copper exactly once. It also checks keyboard and pointer transfers, an invalid drop, Shift-click, a disconnected pipe and saving with a held stack. Repeat with `$env:SOLFALL_MCP_SMALL = "1"` to inspect the layout at 800×500. The longer check lets 64 crushed copper accumulate, verifies that no additional ore is spent while output is blocked, then collects and confirms the machine restarts.

### Workshop vents

Set `SOLFALL_CRUSHER_SAVE` as in [Crusher controls](#crusher-controls). Keep slots 1 and 3 from the same run of `steam.mjs` together. Run `node tools/mcp/vents.mjs`, then repeat with `--small`.

The first session covers a running hearth, saves, reloads and removes the ceiling. It also checks the placement warning when building a hearth under an existing ceiling. The second uses a rotated crusher, covers its rear exhaust with a railing and checks that the boiler stops supplying it. Verify the amber previews and the restart after each obstruction is removed. Each run uses private copies.

### Wiremill and bender controls

Use the layout 0 `electric.sav` written by the [first powered plate replay](https://github.com/Zilvered/Solfall/blob/e6a4fbf2dc9d194b53584a6acc374786715f762a/tools/mcp/progress/plate.mjs) with a compatible game build. Start just after collecting one plate, with four steel and 13 copper left. A checkpoint from before the turbine was installed is too early.

~~~powershell
node tools/mcp/mill-bender.mjs "captures/mcp-EXAMPLE/electric.sav"
~~~

The hidden session loads a private copy. It rejects copper in the wrong input, checks R on both machines, loads one ingot each and verifies power and steam transfer. Pausing must hold production through **2 Inventory**, **3 Routes** and **1 Station**. Resuming and collecting must return one more plate and two copper wire with the same connections. Inspect both running panels in the test directory. Repeat with `$env:SOLFALL_MCP_SMALL = "1"` for 800×500.

## First Shift progression

Use [progress.mjs](progress.mjs) with the hidden low-graphics client. Each command launches a new valley on layout 0. Wait for a successful exit before passing a printed checkpoint path to the next command. The launcher copies that file into a new test directory and uses F9 to load it. Use checkpoints from this sequence only. The separate steam workshop uses a different terrain layout.

| Command | What to check |
| --- | --- |
| `node tools/mcp/progress.mjs opening` | Start empty, double one copper ore, cancel Basic Mechanics, recover all four samples and restart it. Keep the path to `opening.sav`. |
| `node tools/mcp/progress.mjs locked-order <opening.sav>` | Try the order early, cycle hints, check that building shortcuts stay separate and finish the running study. This optional check leaves the original checkpoint intact. |
| `node tools/mcp/progress.mjs studies <opening.sav>` | Make and load mechanical samples. Complete the first four studies and save `electrical.sav`. |
| `node tools/mcp/progress.mjs supplies <electrical.sav>` | Return to the workshop with furnace materials and save `supplies.sav`. |
| `node tools/mcp/progress.mjs steel <supplies.sav>` | Run six hearths in parallel. Inspect the first ingot in `first-steel.sav`, three active furnaces in `furnaces.sav` and 32 collected steel in `steel.sav`. |
| `node tools/mcp/progress.mjs plate <steel.sav>` | Rebuild the Mechanical bench for pipe and cable, connect river water, run the hammer and wiremill and save `components.sav`. Power an LV bender, collect the first electric plate and reload `electric.sav` after dismantling the bender. |
| `node tools/mcp/progress.mjs samples <electric.sav>` | Make 12 mechanical samples and 12 electrical samples. Check both stacks in the field pack and save `samples.sav`. |
| `node tools/mcp/progress.mjs automation <samples.sav>` | Complete Material Handling, Powered Extraction and Automated Assembly. Accept the order at 0/6 and save `automation.sav`. |
| `node tools/mcp/progress.mjs stock <automation.sav>` | Smelt copper while the furnace makes steel. Check for 12 copper ingots, 8 steel and 2 spare iron in `stock.sav`. |
| `node tools/mcp/progress.mjs tooling <stock.sav>` | Forge rods, press plates and reclaim the bender’s parts. Make a drill head and eight belt sections, then save `tooling.sav`. |
| `node tools/mcp/progress.mjs extraction <tooling.sav>` | Move one LV drill from copper to iron. At each seam, belt one ore through a post into an LV furnace and recover the equipment. Save `extraction.sav`. |
| `node tools/mcp/progress.mjs coils <extraction.sav>` | Feed the LV assembler by belt from industrial storage stocked with plates and manually transferred wire. Save `five.sav` when the research bench receives its fifth coil. |
| `node tools/mcp/progress.mjs trace <five.sav>` | Count the sixth coil only when it reaches the bench. Read the trace, reload `complete.sav` and read it again. |
| `node tools/mcp/progress.mjs water <electrical.sav>` | Take a separate branch from the same four-study checkpoint. Connect the shore intake to the boiler, check the flow and save `water.sav`. |

Replace each placeholder with the quoted path printed by the preceding stage. Look in that run’s `captures/mcp-*` directory for screenshots and `progress.json` with the executable hash and final state. Long stages run thousands of frames. The game handles all gathering, production and research at the normal simulation rate.

### First Plate demo

Build the development client with `cargo build --locked --profile prototype --features dev-mcp,first-plate-demo --bin solfall`. Set `SOLFALL_EXE` to that executable. Use the full game for the seven-study and coil-order checks.

- `node tools/mcp/start-shift.mjs --first-plate-demo --small` starts at the title with temporary profiles. Verify the demo heading, goal and separate-save reminder.
- `node tools/mcp/demo-scope.mjs --small` tries to bypass the full-game cards by selecting, dragging or binding shortcuts. It also checks crafting and the item catalog.
- `node tools/mcp/plate-supply.mjs --first-plate-demo` starts from supplied materials. Interrupt the turbine mid-cycle. Finish a plate behind Build and while unfocused. Check that the notice waits for the player to return. Resume the saved cycle, collect one plate, check the four-study desk, reload and build again. Compare the two workshop summaries.

Run `node tools/mcp/progress.mjs demo` for the complete route. The replay starts empty, holds C for normal gathering, checks tool wear and carries earned saves between five sessions. For quicker material collection, you can also build with `--features dev-mcp,first-plate-demo,playtest-tools`. The log records which gathering method is active. To resume after a stage, append the quoted path to `opening.sav`, `electrical.sav`, `supplies.sav` or `steel.sav`. Use the same build throughout. The [standalone package](../../README.md#first-plate-demo) excludes both development features.

### Machine tour

Use `cargo build --locked --profile prototype --features dev-mcp,machine-tour --bin solfall` and set `SOLFALL_EXE` to this build. Leave `playtest-tools` off to check the controls friends will get.

- Run `node tools/mcp/machine-tour.mjs --small` or `--720`. The replay starts First Plate and the tour from the title. It checks the tools, every live guide target, transfers on all 39 routes, tracking and a Workbench interaction. It saves and reloads the tour, continues it after restart, then damages only a temporary copy of the tour save and backs out of recovery to continue the original shift.
- Run `node tools/mcp/start-shift.mjs --machine-tour --small` to check normal title navigation, graphics, full slots and backup recovery with the extra option. Use `demo-scope.mjs --small` for the ordinary shift’s limits.

For a hands-on check follow the [four stops](../../README.md#machine-tour-for-friends), pause a boiler and check the downstream status. Resume it and compare both LV assemblers with **J**. Save and reopen the tour, then start a fresh tour and check the original supply crate.

### Two automated production lines

Run `node tools/mcp/paired-lines.mjs` with the full game and `dev-mcp`. The replay starts on Valley 1 with studies and a construction kit supplied. It clears the shore pipe route, places 15 stations and pays for one water pipe, two steam pipes, eight LV cables and nine directional belts. Both drills mine actual deposits. One boiler shares steam between two turbines, each with four separate cable connections.

The copper line makes wire. The iron line produces steel plates. The assembler takes both by belt and ships coils to the research bench. Check the assembler while it has only two of the four wires it needs. The prompt should say **Needs 2 more Copper wire**. The replay tries to finish at five deliveries, reloads that save, checks the sixth coil and reads the trace. No hand feeding is needed after the initial fuel loads.

To resume a long run, pass the quoted path to its `steam-pair.sav`, `lv-pair.sav`, `belt-pair.sav`, `running-pair.sav` or `five-pair.sav` as the only argument. Run `cargo test --locked --profile prototype --bin solfall dual_line` to check all six combinations of valley and steam supply. These tests start with the studies unlocked and an exact kit. They check ore conservation, regrowth and every connection, compare the restored workshop with uninterrupted production and repeat the save after reading the trace.

With one boiler, the turbines take turns. With separate boilers, the tests require both turbines to run at the same time. A raised belt clears the second water pipe. Valley 2 swaps the ore lines. Valley 3 needs a second conveyor post and a wood pile cleared from the workshop site.

### Fifty powered furnaces

Generate a new full-game save and run it with the private MCP build. Use a fresh path for each export. The test refuses to replace an existing file.

```powershell
$valley = Join-Path $env:TEMP ("valley-" + [guid]::NewGuid() + ".sav")
$env:SOLFALL_VALLEY_LOAD_SAVE = $valley
try {
    cargo test --locked --profile prototype --bin solfall two_hours_of_powered_production -- --ignored --nocapture
    if ($LASTEXITCODE) { throw "Production test failed" }
} finally {
    Remove-Item Env:\SOLFALL_VALLEY_LOAD_SAVE
}
cargo build --locked --profile prototype --features dev-mcp
node tools/mcp/valley-load.mjs $valley
```

The supplied workshop uses real placement and connection checks on Valley 1. One workbench and 50 sets of intake, boiler, turbine, LV electric furnace and industrial storage make 251 stations with 200 connections. After two minutes to build steam, the export contains 15 minutes of iron and charcoal. The short replay checks the first 50 steel, saves and reloads. Add `--full` to play all 15 minutes at the normal simulation rate and check 3,000 steel delivered.

The separate Rust test advances two hours without rendering. It empties the receivers and transfers fresh stock seven times, checking 24,000 steel, 24 autosaves and nine manual save/load cycles. This checks production and persistence. Use a timed game run to measure frame rate or long-session memory use.

## Parallel checks

Hidden clients can run concurrently without a fixed instance limit. Each has its own local port, token, capture directory and game process. Choose parallelism based on available memory and GPU capacity. Run `node tools/mcp/parallel.mjs` to check four simultaneous hidden clients with independent frame counts and clean shutdown.

## Adding a scenario

Import `withGame` from [session.mjs](session.mjs). Its callback receives `step(frames, keys, mouse)`, `state()`, `capture()` and `perform(action)`. See [the yard scenario](../bevy-mcp.mjs). A step holds virtual keys and applies mouse displacement in pixels **per frame** for 1–600 frames. A subsequent step without keys releases them. The driver advances the gameplay systems only during a step. No input goes to the desktop. Each run closes only the processes it started.

[The test driver](../../src/mcp.rs) is compiled only with `dev-mcp`. Even then the server starts only with an explicit test port and a per-run token supplied by the runner. It binds to IPv4 loopback, accepts only `solfall/test`, and exits after 60 seconds without contact. Keep tests on a trusted development PC. Do not distribute this executable. Use `cargo build --locked --profile prototype` for the ordinary game and run `cargo test --locked --profile prototype` both with and without `--features dev-mcp`.
