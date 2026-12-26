# Ore processing and metallurgy

**Design proposal for review.** Option E sets the scope of the material library. The machine sizes, controls, rates and new routes here are proposals. Recipes are fictional gameplay abstractions. [Industry](05-industry.md) holds the existing bills, [research](03-research.md) the unlocks and [the atlas](resource-atlas.md) the sources.

## What the player controls

Choose how much of the rock to ship, which fractions to recover and what form to sell to the next workshop. Offer three designs for the foundry. A uses fixed recipes throughout. B requires players to manage each melt, pour and cooling cycle. C uses fixed recipes for ordinary production and programmable heats for specialty alloys and bulk casting. The rest of this proposal develops C.

A heat is one batch of molten metal. A player can commission it manually, watch a sample casting cool, inspect the result and save the successful sequence. A tested standard sequence is available from the start of each required process. Automation repeats a saved sequence until an input, service or output is unavailable. No precision clicking or recurring manual test is required.

## A creekside workshop

1. Pick up surface copper and tin. The hearth uses a built-in ingot tray. Smelt 12 copper and 4 tin. Blend three copper with one tin four times, then cast 16 bronze. Save raw copper number 13.
2. Spend six bronze each on the boiler and crusher, two on pipe and two on the research bench. Send the saved ore through steam jaws. Smelt the two pieces in the surviving hearth. Track both ingots back to the trial even when they merge into storage.
3. The first steam target stays at 15–30 minutes. No custom molds, washing, assay bench, pipes for molten metal or precision heat controls are needed for it.
4. Gather fresh copper and tin for the next five bronze ingots for Mechanical samples. Combine bronze, paper and coal dust to make Mechanical samples, then insert them in the research drawer. Basic Mechanics branches into Metalworking and Primitive Metallurgy. A firebrick furnace uses one iron and charcoal to make one steel in 30 seconds. Make wire alongside steel. Press a plate electrically to finish the first workshop trial.

## One deposit, three sensible investments

| Route | Standard copper input | Returned products | Reason to choose it |
| --- | --- | --- | --- |
| Hearth | 9 raw | 9 ingots | Immediate fittings or a remote repair |
| Crusher and hearth | 9 raw | 18 crushed, then 18 ingots | Maximum ordinary copper with little equipment |
| Grinding and selective recovery | 9 raw | 18 ingot equivalents plus recoverable companions | Obtain clean feed or a specific secondary product |

A mill accepts crushed rock. Impure powder smelts directly. A washer gives clean feed and a residue stream. On a cobalt-bearing survey, a separator returns one cobalt concentrate per nine raw equivalents in this trial. Other ores use their own assay. Keep a remainder across partial lots. A standard copper-only vein yields no cobalt. Credit each fraction once, including across splits, saves, regrinding and recycling. Starter ore always meets the standard trial. Apply richer or poorer grades once at extraction, keeping the factory input standardized.

For an ordinary line, direct smelting forgoes unrecovered trace value. A plant that wants the option later can collect marked residues in bulk. Display their remaining recoverable contents. A tailings bin holds a running inventory by fraction, avoiding an inventory slot per rock. Recovery cannot exceed the original assay. Never require the player to build a waste network for the first steam crusher.

## Distinct ore families

| Feed | Main separation | Optional investment |
| --- | --- | --- |
| Native metals and shallow oxides | Crush and smelt | Clean powder for precise blends |
| Magnetite-rich rock | Mill and magnetically separate | Recover vanadium-bearing residue on supported deposits |
| Tin and heavy sand | Wash and gravity-sort | Separate dense accessory minerals |
| Mixed copper, lead and zinc sulfides | Mill, float and filter separate concentrates | Reclaim water and send refinery residues to precious metal recovery |
| Bauxite | Wash and treat in an LV reactor | Recover gallium-bearing residue and reuse process fluid |
| Platinum group concentrate | Split into grouped fractions before selective refining | Run palladium and rhodium in parallel and reclaim plating solution |
| Rare earth concentrate | Separate light and heavy groups | Purify selected elements for magnets, lasers and sensors |
| Scrap and tailings | Sort known scrap or assay mixed returns | Remelt compatible scrap and recover leftover trace content once |

## Read the line from the factory floor

| Station | Visible behavior | Engineering decision |
| --- | --- | --- |
| Jaw crusher | Flywheel and moving jaw crush visible chunks into a chute | Share steam or add another boiler |
| Mill and screen | Rotating drum feeds a vibrating deck, oversize returns by chute | Bypass fine grinding for direct smelting |
| Washer and clarifier | Paddles lift solids while settling tanks return water | Pay for fresh intake or add a return pump |
| Gravity table or magnetic drum | Dense grains split across lanes or magnetic ore rides the drum | Select the module for the assay |
| Flotation bank and filter press | Froth spills into launders and pressed cakes drop onto a belt | Ship concentrate or refine on site |
| Furnace | Charge rises in a skip, coils glow by heat band, a tap fills a ladle | Trade warm standby power against cold startup |
| Casting station | A ladle tilts into a replaceable mold, then an ejector lifts the part | Change molds or dedicate a lane |
| Rolling mill, wiremill and press | Rollers draw stock, spools turn and dies stamp blanks | Choose flexible ingots or dedicated shapes |
| Cooling bay | Hot pieces travel through a marked rack or powered cooler | Match cooling capacity to furnace throughput |

Animation follows completed work. Show machine state through shape, movement, sound and text. A stopped belt or missing utility should be diagnosable at the station without opening a world map.

## Building the foundry

Modularity applies at every scale under the [construction plan](06-construction.md). For example, place a steam crusher with jaws, frame, drive and hand-feed tray as one paid assembly. Later fit a belt hopper or swap the steam drive for an electric motor while keeping the jaws and output chute. A second crushing lane needs space and additional power. For a furnace, start with the integrated tray and add a ladle outlet when the casting hall opens. These retrofits are examples for review.

Start with adjacent machines and belt-fed solids. From MV, offer a configurable furnace with charge hatch, replaceable lining, heating coils, power inputs, service port and output. The build preview identifies missing parts. The previous grade can make the next coil, lining and controller. An integrated casting tray keeps a compact plant viable.

A larger hall can use covered ladles, short heated channels, buffers, continuous casters and overhead cranes. Keep molten stock local. Rail normally carries slabs, billets or concentrates. Simulate a heat band and stored energy per connected vessel. Long unheated holds can leave a solid charge. Reheat in place or unload solid stock for remelting. No permanent blocked pipes or ruined machines after a blackout.

A mold sets the shape. A die or rolling pass sets finished dimensions. General ingots go to storage, billets feed rods and wire, slabs feed plate, and near-final castings feed machining. Rolling and forging remain necessary for specified structural grades. Select the desired part in the recipe browser to see accepted forms and processing history.

Use named product grades only when a recipe needs a different behavior. Keep ordinary copper interchangeable across sources. A failed precision batch returns marked rework stock with a specific cause. Do not randomize quality or fill the warehouse with almost-identical ingots. Reserve room for all outputs before starting a batch. A full residue silo pauses its own line with a visible cause. The player can explicitly redirect future lots to a simpler recipe.

## Progression and commissioning

| Workshop available | New work | Proof the player can automate |
| --- | --- | --- |
| Primitive Industry to Steam | Bronze, steam crushing | Two ingots from the one reserved raw copper |
| Steam to LV | Firebrick steel, hammer, wiremill | Press one plate on the first powered bender |
| LV to MV | Alumina and two-input electric furnace | Hold both power feeds through the first aluminium batch |
| MV to HV | Iron, chromium, nickel and manganese through Kanthal heating and powered cooling | Deliver cold stainless to a hull assembler |
| HV to EV | Ilmenite to rutile, titanium sponge, furnace and cooling | Return recovered salt to the line and make Earth titanium |
| EV to IV | Purified tungsten and steel | Blend four dust of each for eight alloy dust using available coils |
| IV to LuV | Platinum-group separation and plating | Feed both rhodium and palladium into one plated sheet line |
| LuV to ZPM | Mercury concentrate and refractory alloys | Blend four deep-solar metal, two tungsten steel, one osmiridium and one advanced carbon for eight dust |
| ZPM to UV | Fusion II and orbital fabrication | Stabilize the first Darmstadtium lot |
| UV to UHV | Gravity processing and Fusion III | Supply a Neutronium component |
| UHV to UEV | Stellar collector feed and forging | Return cooled Stellarite to a fabricator |
| UEV to UIV | Kuiper concentrate and orbital crystal growth | Prove an Astralium hull section |
| UIV to UXV | Recovered fabrication knowledge and annealing | Place the first Eternium beam |
| UXV to OpV | Field stabilization and cooling | Produce Aeternalis for the Solar Forge |
| OpV to MAX | Mercury Solar Forge | Return Solarium and demonstrate a safe reserve before isolation |

Treat these as candidate proofs that can credit normal production. Keep experimental branches optional. Any ordinary building can hold a full line. Separate ore preparation, hot work and precision finishing buildings can earn the existing district bonuses without changing mandatory yields.

## Numbers worth testing

- One steam crusher at six ore per minute draws 72 steam per minute. Six hammer strokes use 48 more. One 120-unit boiler covers exactly this pair. Two crushers at full speed require 144 before the hammer. Show a shortfall of 24 and allow a second boiler or an electric upgrade.
- A 12/min drill feeds two crushers and three 8/min furnaces. A 20/min lift before the furnaces backs up four pieces per minute. A 40-piece bin fills in ten minutes. Upgrade to a 30/min lift and verify 120 ingots in five steady minutes with adequate steam.
- Stop the coolant, fill the cobalt bin, interrupt a pour and save midway. Restore service and prove all metal, residues and progress are accounted for. Compare the same line in view and far away.
- Compare a compact integrated furnace and a distributed hall on the same orders. Both must finish. Measure energy, throughput, space and intervention time before setting bonuses.
