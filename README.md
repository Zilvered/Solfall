# Solfall

**First Shift 0.0.2a** · First-person industrial game · Rust 2024 and Bevy 0.16.1 · Windows x64

**[Download Friends Playtest v2 for Windows x64 (21 MB)](https://github.com/Zilvered/Solfall/releases/download/friends-playtest-v2/Solfall-Friends-Playtest-v2-Windows-x64.zip)** · [Release notes and checksum](https://github.com/Zilvered/Solfall/releases/tag/friends-playtest-v2)

| Mining deep copper | Moving goods through the workshop |
| --- | --- |
| ![An LV drill sends copper ore along a belt into industrial storage](https://github.com/Zilvered/Solfall/releases/download/first-shift-preview-20261226/v2-drill.webp) | ![A conveyor carries goods between storage units beside a steam workshop](https://github.com/Zilvered/Solfall/releases/download/first-shift-preview-20261226/v2-workshop.webp) |
| **River Valley** | **A deep deposit before drilling** |
| ![Ore scattered across the grassy valley below the mountains](https://github.com/Zilvered/Solfall/releases/download/first-shift-preview-20261226/v2-valley.png) | ![A copper spire rises from a broad deposit in front of the player's pick](https://github.com/Zilvered/Solfall/releases/download/first-shift-preview-20261226/v2-deposit.png) |

[More screenshots and full-resolution clips](https://github.com/Zilvered/Solfall/releases/tag/first-shift-preview-20261226)

Extract the entire ZIP and run `Solfall/solfall.exe`. The friends build includes the [First Plate challenge](#first-plate-demo) and a [Machine tour](#machine-tour-for-friends) with a working factory. Each mode has its own saves.

Choose **New shift** for an empty pack in River Valley or **Continue** to return to your most recent save. Gather supplies, make a pick, mine ore and build a workshop. Machines keep working while you explore. The original movement test yard is still available with `--yard`.

The long-term goal is to grow a riverside steam workshop into an industrial network across the solar system, then escape before the Sun fails.

## Powered Lines benchmark pilot

The [published v1 pilot](https://github.com/Zilvered/Solfall/releases/tag/benchmark-v1) predates the utility index and the integrated graphics controls. New local builds use route `powered-v2` and build `ports-2`. This build adds fixed service fittings, belt rollers and transfer chutes to the machine meshes. Rendering work differs from `ports-1`. Compare runs from the same route, build, scene, resolution and graphics settings.

Extract the complete Windows ZIP and open **Solfall Benchmark.exe**. Choose Quick or Full and press Enter. The optional extreme stage adds a 5,000-machine test. Each scene fills the primary screen at the Windows desktop resolution. Stay in focus or press Escape to stop. The final scene shows **Benchmark completed** for three seconds before closing automatically. Review the newest Results folder and share only report.json if desired. See the [tester guide](tools/benchmark/Tester%20Guide.txt).

Build with PowerShell 7 in a fresh output directory. Keep these dedicated benchmark binaries separate from the game.

```powershell
$env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"+[char]31+"--remap-path-prefix="+$HOME.Replace('\','/')+"=/build"
cargo build --locked --release --features benchmark --bins
./tools/benchmark/package.ps1 -ReleaseDir ./target/release -OutputDir './build/Solfall Powered Lines ports-2'
```

Adjust ReleaseDir if CARGO_TARGET_DIR is set. Run the extracted launcher with `--hidden-test` for a six-stage diagnostic or `--quick` for one visible fullscreen stage. Hidden scores are unsuitable for comparisons. The JSON fields `engine_fps` and `low_1_fps` measure game-loop updates. Displayed FPS remains unmeasured.

## Run the game

On the development PC, use the Solfall playtest shortcut. To build from a checkout with Rust and the MSVC build tools installed, run this in the project root.

```powershell
cargo run --locked --profile prototype
```

From the title screen, click an option or use **↑ / ↓** and **Enter**. **Esc** goes back. **New shift** offers three valley layouts. **Load shift** lists the manual slots and autosave, including any available backups. **Settings** opens [Graphics](#advanced-graphics) or [Audio](#audio). The valley waits while you choose.

By default, use WASD to walk, Shift to sprint, Space to jump and the mouse to look around. R returns to the starting point with your equipment and Escape opens the pause menu. Press F3 for diagnostics, F4 to switch between smooth and raw mouse input, or hold F5 for a constant-speed turn independent of the mouse.

In the valley, press **Esc** and choose **Controls** or press **F2** while paused. Choose **Direction keys** for WASD, arrows or a custom layout. Select **Jump** or **Sprint** to change those keys individually. Press the new key or Esc to cancel. **Apply and back** saves the changes for all valleys on this PC. To start over, choose **Direction keys → Reset all six**, then apply. Inventory shortcuts and menu navigation keep their usual keys.

**Pause on Alt-Tab** in the Escape menu starts on. Turn it off to keep the factory running while you use another window. The game releases the mouse and ignores held input in the background. Manual pause stays in effect either way. This setting is saved across worlds.

### Audio

Choose **Settings → Audio** at the title or **Esc → Audio** in a shift. Pressing **A** while paused opens the same page. Master volume starts at 50% and footsteps at 20%. Tools & gathering, machinery, interactions and warnings each have their own level. The quick Footsteps control on the pause screen adjusts the same setting.

Drag a slider or use **↑ / ↓** to select one and **← / →** to adjust it in 5% steps. Zero mutes that category. **R** resets the selected slider and **Backspace** resets all six. **Enter** applies the levels to this profile across worlds. **Esc** cancels the edits. Listen for different sounds when striking wood and rock, the nearest working fire and steam, and completed studies. A swing through empty air stays silent. Use `--mute` to skip the sound device entirely. Automated checks and camera tours stay silent.

### Starting a shift

For a direct launch in the full game, use `--valley=0`, `--valley=1` or `--valley=2`. These correspond to Valley 1, 2 and 3 in the menu. The layouts change the ore locations on the same 1 km² terrain. **Hold left-click** on fallen branches to gather four wood. Press **B**, then **1** for the Workbench, aim at clear ground and press **E** to place it. Collect three loose stone, two more wood and one fiber from tall grass. Right-click the Workbench, choose **Stone pick** and click **Craft**. Press **Esc** to leave crafting. A newly crafted gathering tool selects a free hotbar slot when possible. Check the highlighted slot before mining a seam. Sprinting and gathering require no food.

For a private test run, `cargo run --locked --profile prototype --features playtest-tools` adds **G** to gather up to 64 at once. Leave this feature off when sharing a playtest. Machine loading and the graphics menu keep their own G controls in all builds.

**Wrong tool in hand?** Aim at the resource and middle-click or press **T**. This selects a matching tool already on the hotbar. Otherwise it tries to move an iron tool, then a stone tool, into a free slot. Full hotbars and locked stacks stay intact. Press left-click separately to gather. On a machine, the same shortcut copies the machine for placement.

### Surface seams and deep deposits

Use a pick on low seams. A fresh copper or coal seam holds 160 units, an iron seam 128 and a tin seam 64. Each swing takes up to four. In the full game a drill can also work these seams.

Look west of the starting terrace for **a narrow spire in a wide bed of ore**. Large copper, iron, tin and coal deposits are **infinite**. One powered LV drill can work each bed and needs room for its output. Aim at the spire for the center bay, or aim at level ground on the bed to line up your conveyor. The snapped drill center must be within three metres of the spire. Dismantling the drill reveals the spire again.

Existing deep deposits become infinite when you load a save. A previously exhausted bed stays flat so buildings and players above it remain safe. You can still place a drill there. Low seams keep their saved stock. The First Plate demo ends before Powered Extraction.

Choose **Crush copper**, **Crush tin** or **Crush iron** in the Steam crusher. One raw ore gives two crushed pieces. Smelt both in a Hearth or, in the full game, an LV electric furnace. Direct smelting gives one ingot instead. Only the two halves of a single copper ore count for the opening trial.

### First Plate demo

The private Windows demo opens on **First Plate Demo**. Start a shift, follow **J** to the first copper trial, then finish the four studies through Electrical Theory. Turn steam into electricity and press a steel plate with the LV bender. The first electric plate completes the trial. Your machines keep running. Open **J** to see your plate count, stations and connections, or keep expanding the workshop.

The full game adds electrical samples, further research, conveyors, drill automation and the six-coil order. Demo build cards marked **Full game** stay in place so the shared shortcuts keep their positions. The default build still opens the full game.

For a local Windows x64 demo package, run these commands in PowerShell 7 with the Rust MSVC toolchain. Use a new output name each time. Adjust the release path if `CARGO_TARGET_DIR` is set.

```powershell
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=/build" + [char]31 + "--remap-path-prefix=" + $HOME.Replace('\','/') + "=/build"
cargo build --locked --release --no-default-features --features first-plate-demo --bin solfall
./tools/demo/package.ps1 -ReleaseDir ./target/release -OutputDir './build/Solfall First Plate'
```

The [packager](tools/demo/package.ps1) uses Cargo’s local dependency cache for notices. It writes a folder, a ZIP and its SHA-256 checksum. Extract the ZIP before opening `Solfall/solfall.exe`. The included [tester guide](tools/demo/Tester%20Guide.txt) covers the first steps and saving. Keep private test builds out of Git.

### Machine tour for friends

In the friends build choose **Machine tour → Start fresh tour** at the title. **New shift** still starts First Plate from scratch. The tour opens in a stocked Valley 1 with all studies unlocked. You can walk around, open machines, take outputs, change recipes, move equipment and rebuild lines. The machines consume real supplies. Start another fresh tour to reset the layout and stock.

Press **J** to find a machine. Choose **Workshop** or **Industry**, then click a name to see its job and live status. **T** advances to the next type. **Left / Right** compare examples of the same type. **Enter** tracks the selected machine, **Backspace** clears the marker and **Home** returns the guide to the first stop. Right-click a machine in the world to inspect it.

- Start between the three benches and two furnaces. The wooden crate at the end of the row has spare materials.
- Follow the river pumps and boilers to the steam crusher, hammer and wiremill. Take crushed ore back to the Hearth by hand.
- Follow steel from industrial storage through the splitter, both belt lanes and the merger to a powered LV bender. Check for plates in the second store.
- In the north, follow copper and iron from the drills to the assemblers. Open the research bench after the sixth coil arrives to read the trace.

Use **Machine tour → Continue tour** or **Load tour** after restarting. Tour manual saves, backups and autosave live in `machine-tour` inside the [demo save folder](#saving-a-shift). Tour saves stay separate from ordinary shifts. Graphics, audio and control settings are shared with First Plate.

To package the friends build, keep the path remapping from the [demo instructions](#first-plate-demo) and run both commands below. The packager checks which edition the executable contains. The ordinary demo command omits the tour.

```powershell
cargo build --locked --release --no-default-features --features machine-tour --bin solfall
./tools/demo/package.ps1 -MachineTour -ReleaseDir ./target/release -OutputDir './build/Solfall Friends Playtest'
```

### Field pack

**E** or **Tab** opens and closes the pack. **1–0** or the wheel in the world selects the active hand. **F** swaps hands. Select a pick for seams and outcrops, an axe for standing trees and resin, or a shovel for clay and sand. Each successful hit gathers four units or whatever remains, spending one use. Stone tools last 384 hits. Iron tools last 1,152 and swing faster. The private **G** shortcut still spends one use per unit. If you run out of loose stone, select an empty slot and chip an outcrop one stone at a time. The wooden hammer remains reusable.

| In the pack | Action |
| --- | --- |
| Left-click, then click again | Pick up, place, combine or swap stacks. Escape cancels what remains on the cursor. Arrows and Enter also work. |
| Right-click | Pick up the larger half or place one from the cursor. |
| Drag an item | Release on the destination to move it directly, including from the top row to the hotbar. Hover over an item to see its name. |
| Pick up first, then drag | Spread a carried stack evenly with the left button or place one per slot with the right. |
| Double-click | Gather matching items into one stack. Shift transfers matches instead. |
| Shift-click or Shift-drag | Move stacks between pack and hotbar, or into the open machine. Scroll down over a stack to send one, up to bring one back. |
| Hover and press 1–0 or F | Swap with that hotbar slot or the offhand. In a machine panel, use Shift + number to assign a stack. |
| Q or Ctrl+Q | Drop one or the stack under the pointer. In the world this uses the active hand. Right-click nearby, away from machines, to recover a pile. Water and pails stay together in the pack. |
| L, S, O, N | Lock the hovered slot, sort, toggle auto-sort or toggle refill. Manual moves turn auto-sort off. Refill draws an unlocked spare from the pack when a tool breaks. |

The five rows hold 50 stacks per page, with **[ ]** for overflow. Most stacks hold 64. Tools have individual slots and wear bars. The ten hotbar slots can hold real items or [building shortcuts](#first-workshop). The offhand holds items. The gold outline marks your active slot. [Saving a shift](#saving-a-shift) keeps these positions, locks, favorites, recipe pin, tool wear and dropped piles.

**Reserve a stack** by hovering over it in the pack and pressing **L**. Crafting, machine loading, placement, retrofits and connections leave those units alone. A bill shows how many units you can use. Press **L** again to free the stack. You can still equip and wear down a locked tool already on your hotbar.

**B** opens the item catalog inside the pack. **Ctrl+F** searches even for items you have never held. Press Enter to finish typing. Hover and press **R** for production, **U** for uses or **A** to bookmark. Repeat R or U to cycle alternatives. Click an ingredient or product to follow its recipe. Backspace goes back or clears the search. **P** pins a recipe on the HUD. Ingredient counts compare unlocked stock with the cost of a batch.

### Crafting

Press **V** to open Crafting or right-click a bench for its recipes. **W** shows the Workbench, **M** the Mechanical bench and **G** the Engineering bench. Scroll through the grid with the wheel or use the arrow keys. Click a recipe to inspect its ingredients. Use **Ctrl+F** to find a recipe or product by name and **Craftable only** to filter by materials, research and nearby benches.

Click **Craft** or press **Enter** for one batch. **Shift-click Craft** for up to one stack of output. For example, 16 wood yields 64 planks, 3 wood yields 12, and a pick is a stack of one. Only complete batches use materials. **All** uses every available batch. **1–0** crafts the corresponding visible recipe. **Space** repeats the last successful craft. **P** pins the selection. **Tab** switches to the pack. **V** or **Escape** closes Crafting after you finish searching.

The **Workbench** makes all tools, water pails and basic supplies such as planks, paper, bronze blend and mechanical samples. Build a **Mechanical bench** with four planks and two stone for bronze pipe, casings, gears, steam valves, cables and glass panes. After Electrical Theory, use an **Engineering bench** for circuits, motors and other LV parts. You can inspect recipes anywhere. Stand near the bench named on the card to craft.

From the [field pack](#field-pack), **M** opens Crafting for a selected bench recipe. No ingredients are spent until you craft in that screen. Machines keep working while you browse.

### Field guide

Press **Esc** while exploring and click **Workshop tutorial** to turn the objective and starter tips on or off. Your choice applies to all valleys on this PC and survives restarting the game. Turning it off stops **Follow steps**. The field guide, manual tracking and machine controls stay available.

With the tutorial on, press **J**, then **T** for **Follow steps**. The objective shows the next unfinished task without a compass. During smelting, the counter shows collected ingots toward the current requirement. Right-click the hearth and Shift-click its output. The first collection lesson stays complete after reloading. Check future output in the machine. Use **Return inputs** while idle. To stop a batch in progress, choose **Pause**, then **Cancel batch**. Select the new recipe and **Resume**.

Press **J** while exploring to open the field guide. The Workshop chapter starts with four wood for the Workbench and leads to two copper ingots from one ore. The HUD names the next station, how to place it and which recipe to choose as your stock changes. Check the live supply counts and missing ingredients before leaving the workshop. Machines keep running while you read. Select **Boiler** to check the water and fuel separately. If you have fuel but the guide says it is locked, hover over its stack in the pack and press **L** to unlock it.

For **Double copper**, smelt both crushed pieces from the same ore. Collecting the first ingot earns **1/2** even if you spend it. Press **J** to find the matching piece in your pack, in a machine or on the ground. To recover dropped copper, aim away from machines and right-click nearby piles. Collect the second ingot to unlock research.

After you double copper, **J** opens the Industry chapter. In the full game it follows the seven studies, your first electrically pressed plate, the factory checks and the six-coil order. The First Plate demo includes four studies and ends its guided goals at that plate. Save one steel ingot for the LV bender. Only a plate pressed there counts toward Material Handling. Only coils delivered to the bench count toward the order. Use **Page Up** for Workshop and **Page Down** for Industry.

Use **↑ / ↓** to select a step and **← / →** to cycle through its destinations. **Home** returns to the suggested step in the latest chapter. To show the compass, choose a destination and press **Enter** for **Track**. This stops **Follow steps** and returns you to the valley. You can also click the rows and controls.

Follow the heading and distance, then aim at the object for its controls. The compass points straight toward the target, so walk around obstacles. Open the guide and press **Backspace** to clear either tracking mode. **J** or **Escape** closes the guide. Before opening it, close other panels and press **Escape** to put away any active B, H or X tool. Save shortcuts close the guide. Loading a save clears the tracked destination and restores the saved recipe pin.

### First workshop

Press **B** in the world to open the build menu. Choose **Machines**, **Timber** or **Metal** with a click or Tab. Browse with arrows or **[ ]**, then press Enter. You can also click a card or use a number for the first ten choices. **0** selects the tenth machine, including during placement. The preview is free. **F** rotates and **E** places. Escape cancels.

Drag a card onto a hotbar slot or highlight it and press **Shift+1–0**. Dropping outside the bar cancels. An unlocked item moves back into the pack. **Right-click** a shortcut to clear it or drop another item on it in your pack. **Ctrl+1–0** clears it from B. Use the number or wheel in the world to start a preview. Shortcuts survive reload and cost nothing until placement. Right-click a card to hold its materials list in view while you move across other cards. Select an ingredient to see how to make it.

After building the Workbench and crafting a stone pick, gather eight more stone. Press **B**, choose **2** for a hearth and press **E** to place it on clear ground. Mine the green copper seam and the dark coal seam. After placement, aim at the actual station to see its controls and any missing materials.

Before you double copper, aim at a hearth and select a recipe with **[ ]**. **G** loads the amount shown for the first steam line. For example, mine 16 copper ore and four coal. The first copper batch takes 12 ore and leaves four in your pack. Save one for the crusher. The preview counts stock already loaded in other hearths, finished ingots and remaining heat. It skips locked stacks and uses only as much as your supplies can support. **C** still loads in bulk and may select another recipe if you run out.

Gather 8 more stone for a second hearth. Run tin in it while the copper smelts. Shift-click the output of each machine in its panel. Choose **Bronze blend** near a workbench, then **Cast bronze** in a hearth. For a short steam line, cast 16 bronze and make two casings, two gears and a steam valve at the mechanical bench. Choose **Plank** at the Workbench if you need to build the Mechanical bench. Make one batch of **Bronze pipe** at the Mechanical bench. Save the remaining bronze for later.

Keep one hearth for smelting. Aim a boiler preview at the other hearth to retrofit it. Craft a water pail at the Workbench from 3 iron and left-click the river with the pail in your pack. Load the water and fuel into the boiler. Place a steam crusher and connect steam with **X** at the boiler, then **E** at the crusher. Use **G** on **Crush copper** to load one ore. Take the pair, choose **Smelt crushed copper** at a hearth and load both pieces. Take both ingots to finish the workshop chapter.

| Context | Controls |
| --- | --- |
| Equipment preview | Choose a machine in B. Use [ and ] to cycle, F to rotate, right-click or E to place, Shift+E to place and repeat, Escape to cancel |
| Copy a machine | Aim at an installed machine and middle-click or press T. The preview copies its type, facing and selected recipe. Each placement costs the full bill. |
| Move a machine | Aim at it and press M. Aim at a new site or keep aiming at the machine and press F to rotate. Right-click or press E to confirm, or Escape to cancel. |
| Installed equipment | Aim at it and right-click or press I. Production continues while you inspect it. Escape closes the panel. |
| Installed hearth | Copper takes five seconds per ingot. C loads in bulk, P pauses and U returns unused inputs. Open the [station panel](#station-panel) to take output. |
| Workbench | Right-click for the [crafting grid](#crafting). In the world [ and ] select recipes and C makes a batch. |
| Machines | [ and ] select a product. Aim a boiler or firebrick furnace preview at an existing hearth to retrofit it. K dismantles a station and returns materials. |
| Storage | Right-click to open the container above your pack. Drag, right-click to split, or Shift-click to move a stack in either direction. |
| Pipe or cable | X selects the source. Aim at a destination to snap to matching ports. Use [ and ] to change service, then E to connect or Q to recover. Hold Shift with E or Q to keep the source. Escape cancels. |
| Conveyor | B → Conveyor. Click or press E at the output, then the input. F reverses the direction. Use Page Up and Page Down for a raised crossing or a standard span. Escape finishes. |
| Research bench | C inserts samples. [ and ] select a study. Enter starts it. Once all studies finish, Enter starts the coil order and later records a reading without opening the panel. |
| Pack | E or Tab opens the [field pack](#field-pack). The number row equips a stack while exploring. |

**Moving a machine** costs no materials and keeps its inventory and current batch. Construction reaches 14 metres from the nearest face. Stay within reach of both sites. Disconnect lines first with X at each source and Q at its destination. Drills stay on their seams until dismantled. Open a machine or gather resources from close up.

To build a row of tin hearths, select the tin recipe on one hearth. Aim at it and press T. Use Shift+E on each clear site and E for the last one. Each machine has its own supply, job progress and connections. Changing machine type drops the copied recipe. To retrofit a hearth, start with B. Choose the boiler or furnace card and aim at the hearth. A retrofit always closes the tool.

To supply two steam machines, aim at the boiler and press X. Follow the arrows toward the first machine. The preview shows the price and stock or the reason a line cannot fit. Press Shift+E for the first branch, then aim at the second and press E. Each branch needs its own free inlet.

**Pipe and cable connections** snap to the facing sockets on both machines. Look for low turquoise water connections, copper steam flanges and yellow LV plugs on fixed electrical boxes. Pipes lead into the pump, tank or drive. A power lead terminates on the stationary housing even when a wheel is turning. The triangles point apart at an output and together at an input. Check **OUT → IN** before pressing E. If the output is occupied, approach from another side by choosing a different destination or move the receiving machine. Disconnect an occupied input before connecting a different source.

**Primitive machines, steam machines and wooden crates are loaded by hand.** At LV, use industrial storage with visible ports and an electric furnace with LV power. For a conveyor, follow **OUT → IN**. Line the deck up with the roller opening. Look for a shutter on industrial storage, a collector below the drill and feed ramps at the bender. Click endpoints or drag from the first to the second. Click clear ground for a post, continue through turns and slopes, or stop and resume later. Each confirmed span remains in place. Press **F** to start from the receiving end. With a source selected, aim at the other end and press **Q** to recover a span. Yellow arrows point toward the receiver even when the belt stops. Leave clearance around machines, pipes, cables, other belts and terrain.

To check a line, press X at the source and keep aiming at the receiver. After ten seconds of simulation, belts show deliveries per minute and utilities show the percentage of steps with flow. The readout also shows pauses and blocked belt deliveries. Shift+Q recovers the parts and any cargo in transit while keeping the source selected for a new destination.

### Station panel

Right-click a station or aim and press **I**. Click the recipe name above the progress bar to see the available jobs and their research requirements. Choose one directly between batches. On a long assembler list, scroll or use the arrows to reach more jobs. A workbench opens [Crafting](#crafting). In a storage crate or industrial container the top rows hold stored goods and the lower rows belong to your pack. Rearranging contents keeps their slot positions across saves.

- In a machine panel, **1–5** switch tabs even when your mouse rests over a stack. **R** selects the next recipe when available. Use **Shift + number** to put a hovered stack on the hotbar. After arrow navigation, this uses the selected stack until you move the mouse.
- Choosing a different **hearth** recipe between batches returns ingredients, unburned fuel and finished goods to your pack. Heat from burned fuel stays in the hearth. If the pack lacks room, the recipe and contents stay put. Finish an active batch or pause and return its inputs first.
- Hover over a stack to check whether the machine can use it. Click a material or fuel row to add one. Shift-click or drag a stack from the pack to fill a compatible input. Right-click a material row to take one spare back. The active batch keeps the ingredients it needs. Water stays in the boiler. Use the Research tab for sample returns.
- **Shift-click the output** to take a stack, **drag** it to an unlocked slot or **right-click** to take one. While holding output, press a number to send it straight to that hotbar slot. Release outside the pack to cancel a drag. The panel shows how much is available.
- Use **Return inputs** while idle or **Pause** and **Cancel batch** during a run. Open the detailed station controls with **H** for extra actions such as a retrofit.

In a list, click a button or use ↑ and ↓ to pick a row, ← and → to choose an action and Enter to confirm. Page Up and Page Down move between pages. H reveals a hint when available.

* **1 Station** shows the current job, progress, supplies and available controls.
* **2 Inventory** moves one, half or as many items as fit. Use this view for precise input quantities and returns. Crates leave worn tools, pails and water in the pack. Boilers accept water.
* **3 Routes** appears on stations with ports and shows connected equipment and cargo in transit. Press R here to choose a destination, aim at it and press I to inspect a utility route. The same socket and clearance checks apply here as in the world. Use B → Conveyor to lay belts.
* **4 Research** opens the research bench’s sample wells and studies. In the full game, **5 Order** shows the delivery record and solar reading.

Right-click the research bench and open **4 Research**. Choose a study to see its requirements, unlocks and time. Click **Insert one** beside a sample well or **Fill both** to load available unlocked samples. The demo has one well and uses **Fill well**. Choose **Start**. The bench spends samples when it finishes. **Pause** keeps progress. **Cancel & return all** resets progress and gives the samples back.

Use **↑ / ↓** for rows and **← / →** for actions, then **Enter** to confirm. **H** toggles a hint. Starting a study or reopening one in progress puts keyboard focus on **Pause** or **Resume**.

In the full game, right-click the research bench and choose **5 Order** to watch the instrument. Select the first row and press **Enter** to start the order. When the bench shows six coils received and four line records, choose **Read trace** and keep the panel open for four seconds. Use **Read again** to replay the reading without spending more coils.

#### Crusher, wiremill and LV bender

At the steam crusher, steam wiremill and LV bender, the **Station** tab keeps your [field pack](#field-pack) below the machine. Select a stack to highlight a matching input. The two side slots show what the machine holds. The center shows what one batch makes. The progress bar follows the live machine. The supply line identifies the boiler for steam or the turbine for LV power. When the machine stops, look for the station number and repair instruction. Aim at the machine to highlight its connected supply route back toward the source. For example, if the turbine is paused, go to the named turbine and press **P**. Time remaining assumes rated speed, so a shared supply can take longer.

- Drag a stack onto the input or Shift-click it to load as much as fits. Right-click the input or output to take one. Active ingredients stay reserved. Clicking the input or pressing **G** loads one of the required material. **Shift+G** loads as many as fit.
- Use **Space** to pause or resume. Click the recipe name to choose a crusher or wiremill job. The bender always presses steel plates. Take finished products from the output slot.
- Open **2 Inventory** for precise quantities and returns or **3 Routes** to inspect pipes, cables and belts. **1** returns to the machine. **Escape** cancels a search or move before closing. Use **V** in the world for [crafting](#crafting).

### Build a workshop

Leave **1 m clear above the chimney** on a hearth, boiler or firebrick furnace. Keep the copper grille on the **back of the steam crusher** clear of building pieces. An amber preview means you can build there but the exhaust will be blocked. Aim elsewhere or press **F** to turn the crusher. To restore production, aim at the obstruction and use **H** then **Q** to recover it. The machine keeps its current batch. If you paused it yourself, press **P** to resume.

Choose **Timber** or **Metal** in the B menu, or press H for the structure tool. Use the number row or [ and ] to choose a piece, F to rotate and T to switch between timber and metal. Select 1 for a foundation and use Page Up or Page Down to set its height. The preview shows the materials needed or why the piece cannot fit. E places a piece and keeps the tool active. Q recovers the targeted piece when it no longer supports a machine or another part. H or Escape puts the tool away.

For a first doorway, saw two batches of planks at the workbench. Aim at level ground, choose H then 1 and place the foundation. Use 5 for a roll-up door. Leave construction mode and aim at the shutter to open or close it with right-click or C. Use 8 for stairs. With a sign selected, V cycles through available inscriptions. Machines can stand on bare ground or level decks. A drill still needs an exposed seam.

[Building geometry](src/building.rs) defines the 12 pieces and collision rules. [Site actions](src/site.rs) check support and charge the pack. [Construction controls](src/shift/construction.rs) share the player's aim with gathering and machine operation. Saves include placed pieces, finishes, doors and signs.

### Saving a shift

Press **Esc** in the valley. Choose **Save / quit** or press **F6** while paused. Select **Save shift** to keep playing or **Save and quit** to close the game once the write succeeds. Choose one of three manual slots. An empty slot saves immediately. If a save or backup is present, choose **Replace save** to confirm or **Back** to pick another slot. The game stays paused on a failed save. **Quit without saving** asks before discarding progress. **Esc** backs out one screen at a time.

Save and load shortcuts close the station panel so you can see the selected slot and any recovery prompts.

**New shift** selects the first free manual slot. If all three are occupied, choose a slot. The game warns you before starting with an occupied slot or an existing shared autosave. Starting a shift does not write a save. **Continue** uses the latest file time across the four slots. For a missing or damaged primary, **Use backup** opens the proposed copy and **Back** leaves it alone.

During play, F6 saves to the selected manual slot. F7 cycles through the three manual slots and Auto. F9 loads the selected slot, replacing the current session. The automatic slot updates every five minutes of simulation. Saving is asynchronous. Wait for confirmation before exiting.

During play, if a damaged primary has a valid backup, F10 accepts that recovery and F7 cancels. Autosaves wait for this decision. On Windows the full game uses `%LOCALAPPDATA%\Solfall\saves`. The [demo](#first-plate-demo) uses `%LOCALAPPDATA%\Solfall\demo\saves` for both settings and saves. Without a local application data folder, these paths fall back to `saves` and `demo\saves` beside the executable. Each edition opens its own saves. Automated sessions use their own working directories.

When opening a world from before directed conveyors, the game takes down the old belts. It returns their paid sections and cargo to your pack so you can rebuild between compatible ports. Existing pipes and cables snap to the new ports. If a line would cut through an obstacle or share an occupied socket, its sections return to your pack for rerouting. Machine contents remain in place. Older survival saves also lose berries, roots and hunger. Loading leaves the original file intact. Use **F7** to choose another manual slot before saving with **F6** to keep a separate copy.

For the live opening check, run `node tools/mcp/gather.mjs 0` with the [development client](tools/mcp/README.md). Repeat with 1 and 2. Each run starts empty, builds the Workbench, crafts a stone pick and mines a 64-unit copper batch.

### Advanced graphics

In the valley, pause with Esc and choose **Graphics** or press G while paused. Click the arrows or use Up and Down to select a row and Left and Right to adjust it. R resets the selected row. Backspace restores the High preset. Press Enter to preview, then Enter again within 15 seconds to keep the changes. Escape, loss of focus or a timeout restores the previous view. Escape in the editor discards edits and returns to the menu you opened it from.

Start with Potato, Low, Medium, High or Ultra. Changing one value creates a Custom profile. The default High uses HDR tone mapping, MSAA 4× and two 2048 px sun shadow maps. You can adjust anti-aliasing, tone mapping, VSync, dynamic shadows, map size, shadow distance, cascades and filtering individually. The memory estimate covers the sun shadow maps alone. Turning off dynamic shadows keeps the other sun settings for later. Valley detail, grass distance and ground shading under resources are separate. Distances use the centers of 100 m sections. Changing detail leaves harvestable resources in place.

Confirmed choices live in `settings.sav` alongside the shift saves. Launch with `--low-graphics` to try Low without replacing them. An unsupported MSAA 4× request falls back to FXAA. A device limit can also reduce map size or disable HDR processing. If settings are unreadable, the game uses a valid backup or Low and protects the existing file. To recover, close the game, preserve the settings files separately and copy a known good `settings.bak1` or `settings.bak2` to `settings.sav`. Leave world saves alone.

The executable embeds the artwork and fonts. Include both license notices from [assets/fonts](assets/fonts) when distributing a build.

## Review a build

Use `--demo=workshop` for a 12-second camera pass over a working boiler, crusher, belt and hearth. This prepared scene uses the same factory simulation, skips live controls and saves, and exits automatically. Use `--review-workshop` in a separate empty directory for four hidden stills at fixed times. Both use low graphics.

See the [Workshop Yard test card](planning/prototype-0.0.1.md) for results and remaining hands-on checks. [Project status](planning/README.md) covers upcoming milestones.

For a hidden visual check, run the executable with `--review` from an empty writable directory. It saves five PNGs and exits. With FFmpeg and ffprobe on PATH, run `.\tools\record-playtest.ps1 -Exe .\target\prototype\solfall.exe` from the project root to create a 15-second game-only MP4 and a test report under `captures`.

Add `-Scene workshop` for a 12-second view of the steam line or `-Scene valley` for a 16-second flight over the river, ore and ford. Both tours record 1080p at 30 fps without opening a visible window or reading saves. The script checks the silent H.264 video before removing the source frames. Use `-KeepFrames` to retain them. To capture PNGs alone, start the game with `--record=workshop` or `--record=valley` in a fresh empty directory.

Run `--review-shadows` in both graphics modes to check live sunlight. A hidden window measures the light on two patches of the sprint lane before a test block appears, after it moves and after it disappears. A missed shadow or a patch that stays dark returns a nonzero exit code.

Run [Bevy MCP gameplay checks](tools/mcp/README.md) to drive a hidden development build through the real input systems. The ordinary game has no remote server.

For a 16-second camera tour, launch with `--demo=valley`. The window closes automatically and never grabs the cursor. Use `--review-valley` from a separate empty folder for six hidden stills, including the outer river and ridge. Terrain generation, resource reserves and rendering live in [src/valley](src/valley.rs).

Start with [src/main.rs](src/main.rs). The runtime and its tests live in [src](src). [tools](tools) holds the recording script. Local builds and captures stay out of Git. Source changes are grouped by purpose so a reviewer can read one commit at a time. For a bug report, include the revision, steps to reproduce, expected and observed behavior and relevant test output.

The [factory simulation](crates/solfall_sim/src/lib.rs) runs independently at 20 steps per second. Run `cargo test --locked --profile prototype -p solfall_sim` to check recipes, utilities, transport and save recovery without loading a renderer. The [First Shift scenario](crates/solfall_sim/tests/first_shift.rs) exercises the production path from an empty inventory to the first solar reading. [Player interactions](src/shift.rs) use that simulation through [station placement](src/install.rs), [workshop controls](src/shift/workshop.rs) and [checkpoint recovery](src/shift/saves.rs). [Plant rendering](src/plant.rs) reads a snapshot of the same stations and their cargo.

The [operator panels](crates/solfall_console/src/lib.rs) expose inventory, machine controls, research, routes and the six-coil order as data and typed actions. Run `cargo test --locked --profile prototype -p solfall_console` to exercise them without starting Bevy. The [opening session](crates/solfall_console/tests/opening.rs) follows the actual buttons from an empty pack to the first completed study.

The [Bevy station screen](src/console_view.rs) renders those panels. The [valley controls](src/shift/workshop/console.rs) apply actions after checking reach and clearance. Run `cargo test --locked --profile prototype -p solfall --lib console_view` for binding tests and `node tools/mcp/console.mjs` with the [development client](tools/mcp/README.md) for the in-game check.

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
