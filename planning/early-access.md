# Solfall · First Early Access release

**Approved endpoint.** Finish the first paid Early Access build on Earth at automated low voltage (LV), before petroleum and medium voltage (MV). The detailed content below remains a proposal. Working chapter title **The First Shift**. This is a product scope, separate from the long campaign's chapter numbering. All timings, quantities and performance thresholds are playtest targets.

## Weekly release plan

Target **Thursday, January 28, 2027** for the free Steam demo and **Thursday, February 25, 2027** for paid Early Access. These internal targets assume steady development, available testers and prompt Steam review. Use this calendar through February in place of the [original solo planning estimates](solo-scope.md#time-budget-to-test-against-actual-progress). Review the evidence every Friday and carry any unresolved release blocker into the next week.

### January demo

The demo ends at the first electrically pressed steel plate. Aim for 90–150 minutes for a new player. Let players keep building and explain whether their saves will carry over before they start.

| Week | Work | Check before moving on |
| --- | --- | --- |
| Dec 28–Jan 3 | Playtest the combined opening changes and integrate the fixes that pass. Recruit two initial testers and line up low-end and reference PCs. Owner confirms [branding](#branding-checkpoint), starts Steamworks onboarding and pays the app fee if still due. | Both testers try the opening without coaching. Record time to steam, the first confusing step and recovery from a wrong recipe or blocked vent. Confirm Steam account status and earliest release date. |
| Jan 4–10 | Fix opening problems. Polish water, fuel, research, wire and the first powered press. Set up the demo app, separate save locations and the Windows package. Prepare store art, gameplay footage, Early Access answers and the [media plan](media-launch.md). | Complete a fresh run through the plate. Submit the base store page for review by Jan 8. |
| Jan 11–17 | Finish the demo stopping point, new game and continue flow, settings, readable controls and recovery prompts. Check a clean Windows install and compare the workshop on both PCs. | Both testers reach the plate across sessions and reload their workshops. Submit the demo build and any separate demo page for review by Jan 15. |
| Jan 18–24 | Publish the approved Coming Soon page, aiming for Jan 20. Address review feedback, fix crashes and confusing steps, and retest the packaged demo through Steam. | Verify download, launch, save, restart, first plate and the wishlist link. Confirm approvals and document known limitations. |
| Jan 25–31 | Freeze the demo on Jan 25. Repeat the opening and plate checks, then release on **Jan 28** if ready. Monitor feedback and keep the previous working build available. | Triage crashes, lost progress and stalled players first. Recruit five fresh players for the full chapter and schedule follow-up sessions. |

### February Early Access

| Week | Work | Check before moving on |
| --- | --- | --- |
| Feb 1–7 | Apply demo feedback. Run copper and iron simultaneously from drills through belts to the assembler and bench. Repeat with shared and separate utility networks across every shipping layout. | Leave the workshop during production. Verify six qualifying coils, reload at five deliveries, read the solar trace and reopen the completed world. Check for missing or duplicated goods. |
| Feb 8–14 | Have the five testers play the full chapter. Test a two-hour session, interrupted saves, backup recovery and the [hardware checks](#release-gates-and-cut-order). Finalize pricing, minimum specs, store claims and the trailer. | Aim for four of five to reach steam and diagnose a fault, and three to finish unaided. Submit the complete paid build for review by Feb 12. |
| Feb 15–21 | Resolve tester and Valve feedback. Freeze features. Retest both production lines, the 50-machine stress case, clean installs and upgrades from earlier saves. Rehearse rollback on a private branch. | Check every [release gate](#release-gates-and-cut-order). Confirm approvals, pricing, the Steam release window and a tested recovery build. |
| Feb 22–28 | Make the launch decision Feb 22. Verify the final Steam download on a clean PC, publish known issues and support instructions, then launch **Feb 25** if ready. | Monitor the first 72 hours. Prioritize startup, save integrity and progression bugs. Retest fixes against existing factories before publishing them. |

**Steam timing.** Check the live dashboard before announcing dates. Valve lists a 21-day wait after paying the fee for initial titles and at least two weeks with a public Coming Soon page. Account verification can take longer. Allow time for review and resubmission. See [onboarding](https://partner.steamgames.com/doc/gettingstarted/onboarding), [demo setup](https://partner.steamgames.com/doc/store/application/demos) and [build review](https://partner.steamgames.com/doc/store/review_process).

**If a date slips**, follow the [cut order](#release-gates-and-cut-order). Keep the demo available while fixing the full chapter. Delay paid launch for unreliable saves, broken automation, failed hardware checks or missing Steam approval. Keep petroleum, higher voltages and additional worlds for later.

## What the player gets

Start empty in a new low-poly river valley. Build a personal workshop, double your first copper, harness steam, press your first steel plate electrically and leave two lines running while you go outside. Your factory eventually makes the parts for an instrument that records something unusual about the Sun. The same save remains open for building, improving and exploring. This chapter has a conclusion. The escape from Sol stays at the end of the larger campaign.

A player who likes optimization should be able to ask whether a second boiler, shorter belt or different site would help, make the change and measure the result. A player who likes architecture should be able to put a house and a mill on opposite banks, run a service bridge between them and hang the first plate above the door. Both can reach the same endpoint.

| Stop after | Player has proved | Decision |
| --- | --- | --- |
| First electric plate | They can make power and one part, potentially by hand-feeding every station | Internal prototype and possible demo |
| Two working LV lines | They can extract, route, transform, combine and deliver goods with no hand transfers | Approved first Early Access finish |
| First MV distillery | They can also run petroleum, chemical, aluminium, voltage conversion and liquid-product systems | Later update once the workshop is fun and robust |

## Playable sequence

Use progress evidence and optional hints. Never block machine operation until a player reads a journal entry. These are cumulative targets for a new player following the objectives. A fast player can finish earlier. There is no timer, forced waiting period or challenge tied to hours spent.

| Target | What changes in the world | Completion evidence |
| --- | --- | --- |
| 0–15 min | Gather branches, stone and fiber. Choose a building site. Smelt copper, tin and iron in two hearths | Make 16 bronze and keep one raw copper |
| 15–30 min | Saw planks for a mechanical bench. Make two bronze casings, two gears and a valve. Convert a hearth into a boiler and run the first steam crusher | Take two copper ingots made from the same ore |
| 30–90 min | Automate water, study samples, forge steel, draw wire and insulate cable | Complete four Steam studies, produce steel and wire |
| 90–150 min | Build the engineering bench, turbine and bender. Preserve the first plate as a numbered sign if desired | One electrically formed steel plate. The demo can stop here |
| After the plate to 4 h | Lay directed belts between industrial storage and LV ports. Install a drill and an electric furnace | Observe a mined item entering a powered furnace by belt |
| 4–6 h | Run copper and iron lines, make Electrical samples, improve power sharing and combine products in the assembler | Make the first instrument coil from two feed ports |
| 6–8 h | Complete The First Shift and take the first solar reading | Six qualifying coils reach the bench and the player reads the trace |

Treat 6–8 hours as a hypothesis to test. If a good factory finishes in four hours, preserve the fast route. Extend play through better building choices and useful side goals. Avoid increasing order sizes to fill time.

## Shipping inventory

| Area | First public build | Leave for a later update |
| --- | --- | --- |
| Platform | Windows PC, single-player, offline, first person, keyboard and mouse | Networking, consoles, account services |
| World | One bounded river valley. Trial 1 × 1 km with a river bend, wooded ridge and exposed ore bluff. Start from one proven terrain layout. Offer three validated resource layouts through the seed menu | Full terrain generator, five selectable sizes, weather simulation, distant planets |
| Ground | Walk, sprint, jump, clear brush, snap foundation supports over uneven ground, mine visible outcrops | Free terrain sculpting, deep drilling, giant animated quarries |
| Primitive Industry | Hand tools, construction and metallurgy. No personal survival needs or mandatory combat | [Optional industrial agriculture](../design/resource-atlas.md#optional-industrial-agriculture) after Early Access |
| Harvest | Wood, plant fiber, resin, stone, clay, sand, coal, copper, tin, iron and fresh water. Basic pick, hammer and pail. Group mining up to 64 connected visible units with tool wear | Variable grade, rare earths, geological surveying, washing and tailings |
| Building | Twelve shapes listed below, snap placement, rotate, repeat, dismantle and recover materials. One building or several. No mandatory enclosure | Blueprint editor, district rating simulation, drone construction |
| Machines | Fifteen stations below. Place complete machines from recoverable parts. Expose item ports only on industrial equipment. One hearth conversion demonstrates a retrofit | Custom internals, experimental alloys, heat simulation, giant multiblocks |
| Item routes | One 30-item/min belt with turns, posts, raised crossings, industrial storage, round-robin splitter and fair merger. Automatic insertion and extraction at compatible ports. Stop on full output | Filters, high-speed tiers, loaders, trains, trucks and digital stock systems |
| Utilities | Pail, direct shoreline intake, bronze pipe, one boiler per steam network, insulated cable, one turbine per lossless LV network. Several independent networks allowed | Batteries, line loss, transformers, higher voltages, additional fluids and generators |
| Research | One bench, two physical sample colors, seven required studies, measured evidence, expandable hints and a searchable unlocked-recipe list | Multiple labs, research computing, public tech-tree spoilers |
| Story | One first-plate keepsake, one bench instrument, a short field note and a persistent completion marker | Voice acting, cutscenes, star countdown, full Facility 32 reveal or a substitute escape ending |

The valley is an Early Access test region. A full-size world migration cannot be promised. Keep the original region playable when adding terrain if practical. Communicate any save restrictions before distributing a build.

### Twelve building pieces

Foundation with automatic supports, floor, solid wall, window wall, doorway with door, flat roof, pitched roof, stair, railing, column, lamp and sign. Offer timber and metal finishes on the same shapes. Use repeated floors and rails for bridges. Keep openings broad enough to route pipes and belts. The first plate skin uses the sign. A simple lamp is cosmetic in this release.

### Workshop and industrial stations

| Station | Purpose and reuse |
| --- | --- |
| 1. Workbench | Saw planks and make paper, water pails, bronze blend, pipe and mechanical samples. Craft hand tools anywhere |
| 2. Hearth | Smelt starter metals, bronze blend, glass, charcoal and firebricks. Load and unload by hand |
| 3. Boiler | Convert one hearth. Feed water and fuel, supply 120 steam/min |
| 4. Steam crusher | Double copper or crush coal for experiments |
| 5. Research bench | Stackable sample slots, physical research and final instrument display with a delivery port |
| 6. Steam forge hammer | Form plates and rods before electricity |
| 7. Steam wiremill | Draw copper or tin into wire |
| 8. Firebrick furnace | Turn iron and charcoal into steel at two ingots/min. Place the entire paid structure once |
| 9. LV turbine | Turn steam into a 32/step local supply |
| 10. LV bender | Press a steel ingot into a plate in ten seconds |
| 11. LV drill | Extract from a finite seam or an infinite deep bed. Stop on full output or loss of power. |
| 12. LV assembler | Combine belt-fed ingredients for components, wire, sample batches and instrument coils |
| 13. Mechanical bench | Make bronze casings, gears, valves, cable and glass panes. Supports workbench recipes |
| 14. Engineering bench | Make circuits, motors, pistons, electrical samples and advanced parts. Supports both earlier benches |
| 15. LV electric furnace | Smelt in three seconds or forge steel in fifteen. Use LV power and item ports |

The shore intake, wooden crate, industrial storage, conveyors, junctions, cable and pipe are additional placeable objects. Wooden storage and pre-LV machines have no item ports. Steam pipes and water service still work before LV. The station count measures functional machine designs. Share a frame, panel, port conventions and interaction controls across machinery. Aim for readable moving parts on the crusher, hammer, wiremill and turbine first.

## Research with no circular unlocks

Keep the larger [research tree](../design/03-research.md) as the campaign reference. The temporary LV branch below is specific to this proposed release. Each of the two wells holds a stack. Show the required count per color. Award each unlock once, including after a reload.

| Study | Red | Green | Unlock |
| --- | ---: | ---: | --- |
| Basic Mechanics | 2 | 0 | Forge hammer and optional shore intake |
| Metalworking | 4 | 0 | Wiremill and cutting recipes |
| Primitive Metallurgy | 6 | 0 | Firebrick furnace, steel and rods |
| Electrical Theory | 8 | 0 | Engineering bench, circuits, turbine, electric furnace, bender and the manual Electrical sample recipe |
| Material Handling | 4 | 4 | Conveyor, industrial storage, splitter, merger and LV port automation |
| Powered Extraction | 4 | 4 | LV drill and replacement head recipe |
| Automated Assembly | 4 | 4 | LV assembler, instrument coil drawing and bench instrument |

Material Handling requires the electric plate proof. The other two LV studies can then run in either order. Before a belt exists, hand-load all machines. Before an assembler exists, make the first green samples at the engineering bench with basic circuits, copper cable, a steel plate and a glass pane. The first plate may be hung up. Any fresh steel plate is valid in a science recipe.

- One bronze, paper and coal dust make four red Mechanical samples. Five batches cover the opening. Three further batches cover LV. Total 32 red.
- One basic circuit, insulated copper cable, steel plate and glass pane make four green Electrical samples. Three batches cover 12 green.
- Give the player both manual recipes permanently. Optional repeat orders can use the assembler. The two sample types teach different production chains. Further sciences wait for new technology.

### Recipe gaps to close in prototype testing

Use the existing [early recipe bills](../design/02-progression.md) and [industrial bills](../design/05-industry.md) where specified. Trial these simple missing links. All starter operations use earlier equipment.

- Hand-form the first hammer fittings at the bench. Trial the steam hammer at four bronze, two iron, two timber and one spare bronze pipe. Heat clay into firebrick one for one. Reuse a hearth plus 27 firebricks and four bronze for a complete furnace, including its controller. A replacement hearth costs eight stone.
- Make four conductive graphite from a coal at the engineering bench. Draw two wires per ingot. One resin wraps one tin or copper wire into a short cable. Use tin for generic starter cables. Smelt sand into glass and cut it at the bench. Let a hearth char wood before steel is unlocked.
- Trial one belt kit of eight short sections for one steel plate, two timber and one resin. Let the bench build junctions from belt sections. Basic wooden crates require no research and have no ports. Use industrial storage for belt transfers. Recover the kit cost proportionally on removal. Use nearby exposed copper and iron for a compact route.
- A drill head takes two steel plates and two rods. Use the existing drill bill of eight steel plates, two basic circuits, two motors and a head. No wear or replacement timer for EA. Trial an assembler at one LV hull, two motors, one piston and two basic circuits.
- Check starter supplies well beyond 13 raw copper, four tin, three iron and six coal. Those quantities pay for the copper trial only. Test ore budgets for two drills, an assembler, two turbines, all studies and two failed layouts. Include alternative reachable veins and replantable resin trees. If stock is exhausted, allow safe dismantling and full recovery of machine parts. Show low-reserve warnings and a bearing to the next seam. Test depletion before deciding whether a small salvage fallback is needed.

## Final order · The First Shift

The field note reads *“I need six matching coils. If I walk out of the workshop, will another one arrive?”* The first hint shows the two ingredients. The second reveals a sample layout.

```text
Copper drill → LV furnace → wire assembler ──────────────┐
                                                         ├→ Coil assembler → Research bench
Iron drill → LV furnace → LV furnace (steel) → LV bender ┘
                                ↑ charcoal
```

1. Select the coil order at the research bench. Feed four copper wires and one steel plate by belt for each coil. Deliver each finished coil to the research bench by belt. The drawing shows an automated route. An industrial container can buffer plates or wire made by hand-loading earlier machines. A wooden crate, hearth, firebrick furnace or steam wiremill cannot take a belt.
2. **Six coils with direct electric smelting** use twelve raw copper, six raw iron and six charcoal, plus water and fuel for power. A wire assembler produces two wires per smelted ingot. The manual steam crusher can halve the copper ore cost through crushed copper. Charge the steel furnace with charcoal or provide it by belt. Previously produced stock is valid.
3. Require a recorded automatic copper ore delivery, an automatic iron ore delivery, a working shore intake and an electrically pressed plate in this world. Keep these proofs once earned. For each qualifying coil, both inputs must arrive by conveyor, the assembler must manufacture it and the bench must receive it by belt. Track a simple qualifying batch flag and one receipt per delivered output. A manually inserted coil cannot finish the order. No whole-world ancestry tracking or purity checks on existing stockpiles.
4. Progress survives a backup, a move or a blackout. Never demand a perfect timed run. After a repair the next valid delivery counts. Accept only the first six, consume them once to fit the bench instrument, then stop requesting parts. The system does not need to detect whether the player literally left the room.
5. On the first reading, a needle dips twice. The journal records *“The line held steady. The light outside didn't.”* Show **First Shift complete** and return control immediately. Keep the workshop running, unlock a dated sign finish and let the player repeat the reading. No disaster, timer or story advance while building.

### Can it run on one utility line?

Extend the [workshop rules](../design/utilities.md) to LV jobs. A drill uses 32/step for five seconds per ore. A coil assembler uses 32/step for ten seconds per coil. A wiremill trial uses eight steam and ten seconds per ingot. With mixed loads, alternate ten-second mechanical and electrical windows. Give up to two five-second jobs a turn in an electrical window. Rotate ready jobs, skip blocked outputs, retain progress and charge only actual use. Small capped buffers prevent one machine reserving all the work. No battery is required.

For the automated example, limit the copper drill to twelve ore and the iron drill to six. At rated speed the two drills need 90 seconds of electrical service in total, the copper and iron furnaces 54, the steel furnace 90, the wire assembler 120, the bender 60 and the coil assembler 60. The total is 474 machine-seconds. A single turbine shares those seconds among its loads. Separate supplies allow work to overlap. Include cold starts, belt travel, idle gaps and blocked outputs when measuring elapsed time. Record the resulting water and fuel use and compare with the version fed from industrial storage.

## Why keep building after the reading?

- Measure coils per minute by rerunning the assembler recipe into an ordinary storage crate. Offer a simple surplus use, such as a coil and timber for a decorative signal lamp.
- Compare a shared boiler against a dedicated power house. Try a hilltop mine with long belts versus processing beside the deposit. Rename and hang the numbered plate.
- Build a house, a riverside mill or a factory campus. Complete a single-room run or a second seed. Side records use existing counters. Avoid mandatory achievements and repeat grind.

## Branding checkpoint

Before submitting the Steam store page for review, confirm the public title with the owner. Recheck similar game names, trademarks, domains and social handles in the intended markets. Check the store listing, library title, localized names, artwork, trailer and public links against the chosen name.

Once the [branding configuration](../design/09-technology.md#public-branding) exists, rehearse a rename in a private build. Save a running factory and change a setting in an isolated profile. Change only the public title and artwork, rebuild, then launch through the existing shortcut. Verify the new title appears, the setting survives, manual and automatic saves load from the same locations and production resumes. Check that the regular build and playtest tools still find the executable.

## Release gates and cut order

1. **Prototype.** Empty hands to one working press. Deliberately waste the reserved copper, run dry, block an output, move a machine and reload mid-research. All recover without cheats.
2. **Private alpha.** Build both lines, complete the order on one shared network and repeat with separate networks. Test one workshop, multiple buildings and every supported seed. Walk to the opposite end of the valley during production. No lost or duplicated items.
3. **Outside test.** At least four of five fresh testers can reach steam and diagnose a stopped line using only in-game help. At least three complete the first shift across as many sessions as needed without developer rescue. Record confusion and idle waits. These are suggested checks, not statistical claims.
4. **Public build.** Windows install, clean settings, remappable controls, pause, window and graphics options, volume, UI scaling, text and icon alternatives, inventory quick transfer, autosave, manual slots, rolling backup, version warning and confirmed load recovery. Test a two-hour session and one restart during coil delivery at 5/6. Reopen the same world after completion.
5. **Low-end and reference PC check.** Run the same two-line save on both [hardware targets](../design/09-technology.md#low-end-pc-support). Aim for at least 30 FPS at 720p on the low-end PC and 60 FPS at 1080p Low on the reference PC. Check 900p separately. Maintain 20 simulation steps/s on both. Read the HUD, transfer items and diagnose a blocked belt at each resolution. Repeat with 50 active machines as a stress test. Record frame times, memory, save/load stalls and production totals using the [benchmark procedure](../design/09-technology.md#benchmark-procedure). Validate on real hardware before announcing minimum specifications.

If time slips, reduce resource layouts to one, drop cosmetic finishes and extra records, then simplify belt junction choices. Protect saving, a clear interface, automatic extraction, belt-fed manufacturing and the two-line finish. If those cannot be made reliable, offer the first plate as a demo and keep testing. Leave post-EA milestones unannounced until player feedback and development speed justify them.

[Current plan](README.md) · [Solo scope](solo-scope.md) · [Long-term progression](../design/02-progression.md)
