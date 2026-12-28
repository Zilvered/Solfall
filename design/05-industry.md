# Volume 05 — The industrial economy

### From a deposit to a dispatch order

#### Ore generation and mine footprints • approved C/D hybrid

Give each geological deposit a mapped shape. Choose an open cut or compact drill pad once the equipment is available. Both methods draw from the same finite stock. Sustainable HV deep wells share a separate regional rate (Option D). Equipment details and tuning remain proposals. See the [resource atlas](resource-atlas.md) for proposed sources and processing routes.

Generate rock belts before placing ore. Follow fractures for narrow metal veins, layer coal and limestone in seams, gather copper and associated minerals into broad bodies and concentrate heavy grains in river gravel. Give liquids their own reservoirs. Clip the rock model against the original surface to expose outcrops. Validate starter access by walking distance on every size. Preserve alternative sources for essential ores even on maps missing a biome.

Start with a visible clue. A hand sample identifies the material, a steam bench assays it, an LV probe estimates extent and an MV core rig produces a cross-section with depth, expected products and remaining stock. The map distinguishes sampled and inferred ground. Inspection stays useful without color cues. Recommend a freight route only after the player has surveyed a site.

A pick mines low surface seams. Reserve the tall deposits for powered drills. See [First Shift deposits](resource-atlas.md#first-shift-deposits) for current reserves. The steam winch moves loaded skips. An LV drill feeds a belt. An MV quarry strips cover, cuts terraces and supplies fill stone. A compact bore leaves the surface intact at higher operating cost. Show the planned cut, spoil volume and protected structures before work starts. Pause at a conflict. Never excavate under a building, road or protected discovery. Backfill restores buildable land without restoring ore.

Track extraction per deposit and worked section. Hand mining, grading, quarries and drills share that record. Moving soil cannot duplicate ore. Only reshape the visible surface where a cut occurred. Distant rigs advance from production records with the same supply and storage limits. Validate that return trips, save reloads and overlapping rigs conserve material.

Trial a drill-only copper deposit of 7,200 units feeding a 12/min drill for ten operating hours. Warn at 25% and 10% with remaining runtime and surveyed alternatives. A full belt stops depletion. Compare this runway against the actual time to commission a replacement. At HV a separate deep reservoir might sustain 24/min across all connected wells. A new basin raises total capacity. Retain high-output finite pits for bursts and coproducts. Test that a compact world can finish the campaign.

#### Hand tools and extraction

Loose chips lead to a vein face. A hand lens shows the mineral, host rock, tool grade and direction of the richest sample. A held survey action highlights connected matching faces up to 64 units including the first. A release extracts only the amount the tool can afford. Charge tool wear for actual work. Never sweep up a machine, a pipe or a foundation.

#### Three mining economies

| Grade | Interaction | Limit and recovery |
| --- | --- | --- |
| Hand to LV | Mark a pocket, clear a face, place a small electric drill. | A finite volume. A probe forecasts exhaustion and offers a new bearing. |
| MV | Lay a drill pad and schedule head replacement, fluid and spoil discharge. | A surveyed lease. Relocate the rig or use another surveyed face. |
| HV onward | Drill to a deep reservoir. Install a recovery loop and pumps. | Renewable base output at a regional rate. Extra drills share that rate. |

#### Why keep the original valley?

Once a vein empties, the machine can become a deep-well intake, freight station or museum. Recovery lines need electricity, filters and a serviced head. Avoid random irreparable depletion. A starter reserve or guaranteed fallback route must support the first replacement head. Rare strategic resources stay tied to their worlds of origin.

#### Copper processing, three useful routes

See [ore processing and metallurgy](metallurgy.md) for proposed equipment, foundry controls, material recovery and throughput tests.

In the first workshop, direct smelting gives one ingot per raw copper, tin or iron ore. The steam crusher gives two crushed pieces. Each smelts to one ingot in a hearth or LV electric furnace. A second grinding pass yields impure powder. Smelt directly or wash into clean powder for alloying. A centrifuge can recover a trace cobalt coproduct in addition to the powder. Prototype one bonus per nine operations with a persistent remainder. A washing basin is optional.

#### Transportable measures

Use pieces for discrete parts, mL and L for fluids, metres for lengths, units per minute for rates and seconds for time. Use 1 L as the standard unit for fluid containers. Containers can hold multiple units. Use explicit data for mass and vehicle capacity. No implicit conversion from one ingot to one kilogram.

### Power you can trace with your eyes

Start with [the workshop utility plan](utilities.md). The voltage ladder, line losses and advanced stations below describe later possibilities. The first workshop uses lossless LV wiring.

| Tier | Power per step | Construction metal | Circuit family |
| --- | --- | --- | --- |
| LV | 32 | Steel | Basic |
| MV | 128 | Aluminium | Good |
| HV | 512 | Stainless steel | Advanced |
| EV | 2,048 | Titanium | Processing |
| IV | 8,192 | Tungsten steel | Nano |
| LuV | 32,768 | Plated palladium | Quantum |
| ZPM | 131,072 | Deep-solar alloy | Crystal |
| UV | 524,288 | Darmstadtium | Wetware |
| UHV | 2,097,152 | Neutronium | Optical |
| UEV | 8,388,608 | Stellarite | Exotic |
| UIV | 33,554,432 | Astralium | Cosmic |
| UXV | 134,217,728 | Eternium | Transcendent |
| OpV | 536,870,912 | Aeternalis | Universal |
| MAX | 2,147,483,648 | Solarium | Final |

#### Electrical behavior

Keep a 20 Hz simulation reference. The fictional grid measures energy transferred per simulation step. Expose the grade, number of simultaneous packets, gross power, line losses and reserve separately. The player sees a flow overlay and the receiving machine's actual supply. The bus rating and individual inlet rating are independent.

Four LV packets at 32 carry 128 gross. A 128 load will stall if the route loses four. A local reserve can start it but cannot sustain it. Place a transformer nearer the load, add generation with a rated feeder or reduce competing demand. A transformer changes packet size. It cannot create power.

#### Fault policy

Preview overload before connecting. Default breakers open safely. A dark machine labels the failing segment and offers a route to the transformer. A restart proceeds from control and cooling to transport, production and discretionary charging. An optional engineering difficulty can add repair costs. Never erase a building because of a first wiring mistake.

#### Coil progression

Cupronickel, Kanthal, Nichrome, tungsten steel, HSS-G, HSS-S, deep-solar metal, its alloy, Trinium and exotic coils. The prior coil and its attainable voltage always suffice to make the successor.

### Steam, heat and generation

| Milestone | Generation route | Gross Power per step | Start energy |
| --- | --- | --- | --- |
| LV / MV | Steam, liquid or gas | 32 / 128 | — |
| MV industrial | Four MV amps | 512 | — |
| HV experimental | Fission | 2,048 | — |
| Late HV | Industrial fission | 8,192 | — |
| EV | Advanced / large | 32,768 / 65,536 | — |
| IV | Breeder / station | 131,072 / 262,144 | — |
| LuV | Fusion MK1 | 524,288 | 500M |
| ZPM | Fusion MK2 | 2,097,152 | 2B |
| UV | Fusion MK3 | 8,388,608 | 8B |
| UHV | Advanced fusion | 33,554,432 | 32B |
| UEV | Stellar fusion | 134,217,728 | 128B |

#### A water system people can understand

A boiler has a feed port, fuel drawer, steam outlet, gauge glass and relief valve. The pump shows accessible lift and delivery. Split networks at pumps, tanks and check valves. Show supply, headroom and dominant restriction per segment. Hot and cold return are distinct. Refuse mixed fluids and label the nearest conflict.

#### Steam tuning example

Prototype a boiler at 120 steam units per minute, a crusher at 12 units per ore and a hammer at 8 per operation. Six ore and six hammer strokes per minute use exactly 120. Starting another crusher drains the buffer. Show remaining seconds at the current deficit, then let machines slow safely. A low-water interlock stops the fire. Vent into a clear service space and wait for safe temperature before refill.

#### Power choices

Burn fuel directly, use a gas set, build an optional closed reactor module or invest in storage. A reactor is an abstract heat source with cooling, a turbine, monitoring and automatic shutdown. Fusion needs independent coolant, an ignition charge and a stable plasma load. Measure net export after pumps and computers. A black-start battery or surviving steam line must be able to restore control power.

### Materials and the first working batch

| Target | Production sequence |
| --- | --- |
| Aluminium | Wash bauxite, treat it in the LV reactor and feed alumina to a two-hatch electric blast furnace. Test the recipe under sustained LV supply. |
| Stainless steel | Mix iron, chromium, nickel and manganese. Blast with Kanthal and cool the hot ingot using an MV-built freezer. |
| Titanium | Wash ilmenite, recover rutile, process the chloride with magnesium and return the salt byproduct to electrolysis. Blast sponge and cool the ingot. |
| Tungsten steel | Purify scheelite or tungstate. Reduce the oxide and mix four tungsten dust with four steel dust for eight alloy dust. Use pre-upgrade coils. |
| Plated palladium | Separate platinum-group ores. Purify palladium and rhodium on parallel lines. Plate palladium sheets and reclaim spent solution. |
| Deep-solar alloy | Leach Mercury concentrate. Combine 4 deep-solar metal, 2 tungsten steel, 1 osmiridium and 1 advanced carbon for 8 dust. |
| Darmstadtium | Run an orbital concentrate through the fictional particle and fusion material processors, stabilize it and cast the output in vacuum. |
| Neutronium | Compress refined orbital composites, stabilize and vacuum-process the resulting fictional ultra-dense matter. |

#### Production chains that change the layout

An LV still selects one fraction per run. At MV, distribute simultaneous tower outputs among fuel, lubricant, polymer feed and reclaim. An operator can set minimum fuel stock and divert the surplus. A tower with a full coproduct outlet stops at a batch boundary. Show the full tank and a legal sink.

HV introduces clean air, precision placement and parallel processing. EV recovers reagents, separates industrial air and sorts rare earths. IV and LuV couple hot returns to process heat, with a separate cryogenic plant. Coolant capacity is a throughput limit. Insulation reduces loss. The player can still read a simple supply and return gauge.

#### Commission before upgrading

Require a starter route, then an efficient one. The first aluminium melt runs on two LV feeds. The first stainless batch cools in an MV freezer. A starter lunar concentrate shipment enables the first deep-space samples. The first final processor comes off an OpV line. Every dependency audit begins with an empty inventory of the new grade.

### High-energy materials

| Material | Inputs and final operation | Yield |
| --- | --- | --- |
| Stellarite | 4 Neutronium, 2 Trinium, 1 stabilized exotic matter, 1 stellar concentrate. Forge, compress and cool. | 8 |
| Astralium | 4 Stellarite, 2 Neutronium, 2 astral concentrate, 1 stabilized cosmic particles. Grow and stabilize in orbit. | 8 |
| Eternium | 8 Astralium, 4 Stellarite, 4 condensed cosmic material, 2 stabilized matter, 1 gravitational component. Forge and anneal. | 16 |
| Aeternalis | 16 Eternium, 8 Astralium, 4 Stellarite, 4 compressed matter, 2 gravitational components, 1 cosmic matrix. Stabilize and cool. | 32 |
| Solarium | 32 Aeternalis, 16 Eternium, 8 condensed stellar matter, 4 universal field components and 2 extreme singularities. Process in the Solar Forge. | 64 |

#### Give the fictional materials a job

Stellarite tolerates concentrated flux. Astralium holds alignment in orbit. Eternium supports long rigid frames. Aeternalis protects geometry during a drive pulse. Solarium survives sustained exposure near the failing Sun. Each has a distinct surface finish, processing machine and first-use scene.

#### Electronics

Cut timber and resin boards, laminate polymer, advance to reinforced epoxy, then assemble wafers, surface components and memory. Move to nano fabrication, photonics, superconductors, orbital crystal growth, synthetic wetware and optical logic. Never require organic tissue from animals. Deliver synthetic feedstock from a cultivated substrate line.

#### The last circuit

One OpV fabrication cycle uses a Solarium substrate, two OpV circuits, four universal cores, eight memory matrices, eight optical arrays, four field components, 32 fine Solarium wire, two extreme singularities and 1,152 mL of solder. Deliver four MAX circuits. The new circuit is always visible as the result in the old machine.

#### Salvage

Moving a machine intact preserves the asset. Scrapping it destroys its identity. Recovery ceilings start at 80% for standard machinery, 85% advanced machinery, 75% electronics, 95% structural metals and 90% structural equipment. Price against the cheapest unlocked route. Fractional credit cannot be harvested repeatedly by rebuilding the same machine.

### Industrial supply without combat

#### Design out mandatory combat

Supply each engineering function through gathering, extraction or manufacturing. The first batch must be affordable using existing equipment.

| Required function | Standalone function and first batch | Later route |
| --- | --- | --- |
| Cord, seals and vanes | Wild fiber cord, laminated bark and spring grass vanes at the hand bench. | Weave fiber rolls and stamp reinforced seals. |
| Adhesive | Heat tree resin for binder. | Mineral separation and polymer adhesive. |
| Pressure and catalysis | Use a manufactured pressure cartridge or a sealed catalyst cassette. | Recover spent cases in a press. |
| LV phase bead | Press two quartz blanks and one conductive coil into a phase bead using an LV press. | A crystal line grows batches with a reusable seed. |
| MV focusing lens | Fire a ceramic sleeve in a steam kiln. Fit a phase bead, sleeve and etched glass in an MV assembler for a focusing lens. | Deposit tuned lenses on a wafer line. |
| EV field seed | An HV precision station stacks four lenses, two titanium foils and a stabilized core for a field seed. | Reclaim rejected cores and assemble several at once. |
| Storage and laboratory parts | Use a folded inventory cassette, a ceramic condensate trap or a laboratory gas standard. | Reusable certified modules replace one-off rare finds. |

#### Close the last loophole

An HV magnetic press makes a stabilized core from four ferrite tiles and two wound coils. Ferrite tiles come from iron oxide and fired clay. That press uses an earlier lens, never an EV field generator. Starter ceramic, glass and wire have thermal or mechanical routes. Trace tools, recipe catalysts, scanner permissions and travel keys too.

#### Pass condition

On a fresh save, use only gathering, mining, machinery and observation. Build each first field generator and make its first dependent part. Disable random loot and trading in the test. Disable agriculture too. Wildlife observations can add archive entries.

### Throughput without millions of objects

| Material | Per min | Material | Per min |
| --- | --- | --- | --- |
| Iron | 8,192 | Copper | 8,192 |
| Steel | 4,096 | Aluminium | 2,048 |
| Titanium | 1,024 | Tungsten steel | 512 |
| Deep-solar alloy | 256 | Darmstadtium | 192 |
| Neutronium | 128 | Stellarite | 64 |
| Astralium | 32 | Eternium | 16 |
| Aeternalis | 8 | Solarium | 4–8 |

#### Limits

These are mature production targets per minute. One normal operation takes at most 256 pieces of any ingredient. One construction stage requests at most 16,384 of one item, accepts partial delivery and shows an expanded bill. Check the raw material totals behind nested modules. Do not hide a million-unit grind in a crate.

#### Lanes and overclocking

Steam through MV use one lane. HV allows four, EV eight, IV sixteen, LuV 32 and ZPM onward 64 across all upgrades. Same-recipe lanes share one inventory transaction. Reserve inputs, energy and output space before choosing lane count. Proposed first overclock doubles speed for four times power during the cycle. Offer a lower-power mode and show energy per finished item.

#### A line the player can diagnose

A drill sends 12 raw copper per minute. Two crushers each accept six and return 12 crushed. Three furnaces each accept eight, for 24 ingots. A 20-per-minute lift between stages leaves four more pieces per minute in the crusher buffer. A 40-piece bin fills in ten minutes. Highlight the lift before proposing a fourth furnace. Upgrade it to 30 and prove 24/min for five minutes.

#### Bulk fabrication

Where justified by a new bill, older circuits move from four per run at IV to 8, 16, 32, 64, 128 and 256. Retain a single cheap repair recipe. A factory order stops at its inventory target, with surplus from the final batch visible.

### The first unit of each age

| Tier | First build | Proposed bill |
| --- | --- | --- |
| Steam | Primitive furnace | 25 firebricks and 1 controller, hollow center. Controller uses 4 bronze, a furnace and 2 firebricks. |
| LV | Electric miner | 8 steel plates, 2 LV circuits, 2 motors, 1 drill head |
| MV | Finite drilling rig | 16 steel frames, 12 Al casings, 4 MV circuits, 4 motors, 2 pistons, drill head |
| HV | Renewable drill | 32 stainless casings, 8 HV circuits, 4 motors, 2 pumps, 1 scanner |
| EV | Research complex | 24 titanium casings, 16 glass, 8 EV circuits, 2 arms, 2 conveyors and 4 memory units |
| IV | Supercomputer | 32 tungsten steel casings, 8 racks, 16 IV circuits, 8 cooling units |
| LuV | Quantum lab | 48 plated casings, 8 racks, 16 LuV circuits, 8 coils, 4 coolers |
| ZPM | Quantum array | 64 alloy casings, 12 racks, 24 ZPM circuits, 12 coils, 8 coolers |
| UV onward | Computing upgrade | Retain previous racks. Add 16 new casings, 4 processors, 4 circuits of the current age and 2 coolers per new tier. |

#### Standard modules

For the first motor from MV onward, start with two rods, one magnet, eight winding wire and two cables. A hull takes six plates and two cables. A handling arm takes two motors, a piston, two circuits and two rods. Regular ports come with the shell. Delivering a machine for its certification should never consume the machine.

#### Three ways to increase output

Upgrade an installed drive while preserving its ports. Duplicate a complete production cell with a plan. Or unlock a higher-yield process with extra preparation and recovery. The player compares floor area, peak power, continuous power, service cost and cycles to repay the investment.

#### Singularity pricing

An industrial press consumes 128 common ingots or 32 rare ingots for a base unit. Two base units and a field component make an advanced one. Two advanced and a stabilizer make an extreme one. One extreme unit therefore consumes 512 common ingots or 128 rare ingots before support parts. The common path remains viable. Debit in stages within the 256-per-operation limit.

#### Replacement and maintenance

A worn cutting head gradually loses rate. A staffed parts bin means the service arm schedules a change between cycles. Without spares, show remaining life and reduce throughput gracefully. The first replacement must be possible using an earlier station. A saved design binds to roles and input grades, so a replacement can reclaim its predecessor's work orders.

### Belts, trains and digital orders

| Transport | First use | A reason to keep it |
| --- | --- | --- |
| Chute and pipe | Steam gravity feed, exhaust and water | Cheap, passive and visible |
| Belt and lift | LV item routes at 30 units/min, then 60, 120, 240, 480 | Inspect a moving sample and find the source |
| Truck | MV temporary pit, 480-unit load | Survey a road before paying for permanent track |
| Rail | HV permanent corridors and tank farms | Large batches, mixed stops and passenger travel |
| Local relay | EV urgent small shipments | Fast spare parts at a metered energy cost |
| Freighter | IV onward between worlds | Efficient bulk freight over long distances |

#### Routing rules

Snap a start and end, drag intermediate anchors and choose straight, sweeping or right-angle bends. Preview collisions, supports, slope and throughput. A splitter is round-robin unless assigned filters, ratios or overflow priority. Mergers rotate fairly. Pipes and belts crossing at different heights never bind by accident.

#### The first rail timetable

A steelworks needs 90 pieces of ore per minute. A loaded round trip of eight minutes needs capacity for 720 pieces plus margin. A 960-piece two-wagon train covers 120/min on average. Give the station at least one trainload of buffer. Signal blocks reserve the path only to a safe exit. Show a stopped train's blocking reservation. Deadlocks offer a reversible move to a marked siding.

#### Digital logistics

At MV aggregate stock across connected racks. Give a starter controller eight device channels per face and a dense trunk 32. Show routes, reservations and saturated branches. At late MV define patterns for physical machines. A stock request generates orders, never items. Warehouses work without digital control. At IV allow rapid remote transfer at a premium that keeps ships useful.
