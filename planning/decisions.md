# Design decisions

Record the reason for each accepted change. Keep proposals in their design volume until a choice has been made.
The [factory simulation milestone](../design/09-technology.md#factory-simulation-milestone) applies decision 020 alongside the UI overhaul. Validate production accuracy and simulation speed separately from rendering before the public benchmark so a smooth frame rate cannot hide a slowing factory.

**Decision 020 implementation.** Include [individual graphics controls](../design/09-technology.md#advanced-graphics) in the UI and inventory overhaul so players can tune older PCs and testers can isolate the cost of one setting before the public benchmark. Exact ranges remain subject to hardware tests.

**Native rendering.** Optimize the game at the selected output resolution through the public benchmark and Early Access. Keep DLSS, other upscalers, dynamic resolution and frame generation out of scope so performance claims reflect frames the game renders on the target hardware.

| ID | Decision | What it means |
| --- | --- | --- |
| 001 | Standalone PC game in Bevy and Rust | First-person industrial construction. Engine version remains open. |
| 002 | Low-poly industrial art | Direction D in the [workshop study](../art/direction/README.md) sets the visual baseline. |
| 003 | Building comes first | Start empty. Multiple working buildings earn optional bonuses. One factory can finish every mandatory test. |
| 004 | Original survival scope superseded by 022 | Keep the campaign playable without combat. |
| 005 | Earn research through production | Begin with physical samples at a steam-age bench. Track actual outcomes and keep hints opt-in. |
| 006 | Departure ends the campaign | The final objective is to cross the boundary of Sol. The emergency begins by player choice. |
| 007 | Planning before implementation | Keep design work independent of the engine toolchain until development is requested. |
| 008 | Height-based terraforming (Option B) | Raise, lower, flatten and smooth the surface. Support open pits and terraces. Use built covers for trenches. Freeform tunneling is outside scope. |
| 009 | Procedural geography with handcrafted landmarks (Option D) | Seeds vary the landscape and site locations. Preserve authored discoveries and verify access. |
| 010 | Selectable Earth size (Option F) | Choose 8, 16, 32, 64 or 128 km per side at world creation. Default to 32 × 32 km for regional freight and exploration. Keep the opening walkable on every size. |
| 011 | Hybrid biomes (C with selected D features) | Use 12 land families with regional variations and aquatic environments. Climate shapes geography at generation. Local conditions reward industry and story milestones change the landscape. |
| 012 | Hybrid ore generation (C/D) | Shape mineable deposits with geology. Allow surface excavation and compact drills to work the same reserves. |
| 013 | Finite surface stock and sustainable deep resources (D) | Beginning at HV, serviced deep drills share a regional production limit. Surface mines retain their value for high throughput. |
| 014 | Extensive materials with optional scientific depth (Option E) | Build a broad industrial economy with element discovery, a periodic table, selective separation and optional advanced chemistry and isotope research. Group intermediate products where separation would add repetition. |
| 015 | Modular machinery throughout Solfall | Design every machine family and supporting infrastructure for modular construction, expansion and upgrades from the first workshop through the Ark. |
| 016 | Place complete machines | Craft parts for the bill. Place a working unit in one action. Upgrade in place, snap on optional assemblies or place a few complete sections for large plants. No mandatory internal assembly. |
| 017 | Solo first-game scope | Aim for a finishable game in one to two years. Protect a small playable version and treat the broad design library as long-term scope. |
| 018 | Early Access release strategy (Option C) | Release a polished Earth-based factory game first. Expand progression in stages, keeping departure from Sol as the long-term ending. |
| 019 | First Early Access finish at automated LV (Option C) | Build two working production lines feeding an automated assembly order. Keep the world open afterward. Petroleum and the first MV distillery follow in a later update. |
| 020 | Low-end PC support is a core design requirement | Players on older hardware should be able to grow the same factories. Scale visual detail while preserving production, timing and readable controls. Test each milestone against the [performance targets](../design/09-technology.md#low-end-pc-support) before publishing hardware claims. |
| 021 | Keep Solfall as the permanent internal name | The public title and artwork may change. Preserve repository, build and save identifiers so a rebrand leaves players' worlds and development tools intact. Follow the [branding plan](../design/09-technology.md#public-branding). |
| 022 | [Primitive Industry](../design/01-life-on-earth.md#primitive-industry) replaces personal survival | Let players focus on construction and production without hunger, eating or upkeep penalties. Keep industrial hazards and require a farm-free path through departure. Reserve [industrial agriculture](../design/resource-atlas.md#optional-industrial-agriculture) for an optional later update. |
| 023 | [Evaluate Nanolize before development resumes](../design/10-roadmap.md#nanolize-trial) | After the weekly reset, start small, then [compare the current game with an isolated Nanolize rewrite](../design/10-roadmap.md#phase-0-game-comparison) if the pilot passes. Measure total agent work, correctness, readability and performance. Decide on each tool independently. Keep trial copies separate until an adoption decision. |
| 024 | [Hands-on inventory](README.md#hands-on-inventory-and-tools) | Select real held items from the hotbar, use equipped tools in the world and share stack controls across machinery and storage. Keep the existing visual direction, add searchable recipe navigation and make footsteps independently adjustable. |
| 025 | [Powered Lines benchmark](../README.md#powered-lines-benchmark-pilot) | Use the reviewed NanoLize factory simulation in the game and offline Windows benchmark. Preserve the First Shift inventory and tools. Run the benchmark fullscreen at desktop resolution, show completion and close automatically. Version the reports separately when the simulation or rendering changes. |
| 026 | [Optional workshop tutorial](../README.md#field-guide) | Let players disable the tutorial. Keep the compass out of the tutorial and show it only when a player chooses a destination to track. |
| 027 | [Workshop controls](../README.md#crafting) | Separate storage, crafting and building. Let players bind building shortcuts to the hotbar and operate machines by clicking visible inputs and outputs. Teach collection once per save. Keep rapid resource gathering for private testing only. |
| 028 | [Direct workshop controls](README.md#workshop-playtest-changes) | Design for a first session without tutorial or keybind knowledge. Offer direct recipe choice, predictable drag and drop and replaceable shortcuts. Supersede the collection guidance in 027. Take items from the open output slot, with no world collection key or ready-stock HUD reminder. |
| 029 | [Component construction and LV logistics](README.md#workshop-playtest-changes) | Build complete machines from recoverable parts made on progressively more capable benches. Leave early devices and wooden storage manual. Unlock directed conveyor construction, ported industrial storage and electric smelting at LV. Give water, steam and LV power dedicated fittings. Snap both ends to compatible sockets and reject occupied ports before charging for a link. |
| 030 | [Field comfort](README.md#workshop-playtest-changes) | Give large builds a longer reach, make impacts match the material and let players choose whether production continues when they switch windows. Returning must never strand the player in a menu or leave a key held. |
