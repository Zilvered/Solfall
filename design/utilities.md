# Power, steam and fluid transport

**For review · solo first game.** The full campaign remains a design library. Start with a playable workshop whose owner can see and hear how power moves. Complete machines, one-click upgrades and large snap-on additions are approved. All utility rules and figures below are proposals. No implementation is authorized by this plan.

[Steam and fuel](steam-plan.md) · [Electricity](grid-plan.md) · [Pipes and fluids](fluid-plan.md) · [Industry reference](05-industry.md) · [Solo scope](../planning/solo-scope.md)

## The moment to build around

You have one boiler. It drives the jaws of the crusher beside the creek. Drag a branch to the new turbine, wire a bender and feed it a steel ingot. The jaws coast to a stop. The turbine spins up, the press stamps your first plate and steam returns to the crusher. Walk outside and hang that numbered plate above the workshop door.

Look at the boiler gauge. The engraved marks show who has the next turn. The player can leave the factory alone, give the press its own boiler or move the turbine into a second building. Any of the three works. The difference is how often the jaws fall silent.

## One placement language

1. Select a complete machine. The ghost shows its operating face, clearance, sockets, maximum demand and the full materials bill. Rotate or flip the ports. Place once. Motors, rotors and other recipe parts are paid by the build order. They never need individual positioning.
2. Drag between marked ports. Starting at a water port selects water pipe, a steam outlet selects steam pipe and a terminal selects insulated cable. Preview cost, bends and clearance. Use the same gesture for a vertical run. End on a steam main for an automatic branch. Lines that merely cross remain separate.
3. Confirm the whole run or cancel for free. Refuse a wrong service or occupied inlet before spending. Power and steam work outdoors or inside a house. A decorative building, district rating or separate control cabinet is never required.
4. Inspect a stopped machine even during an outage. Show its state, the first upstream restriction and the affected route. A separate hint offers remedies on request. A rotating shaft, needle and text label communicate the same event. Respect reduced motion and muted audio.
5. Pick Upgrade at the existing machine. Preview changed demand, capacity, retained links and refunds. A snap-on fuel hopper can accept an existing belt. Later, place a whole condenser or second generator bay. Keep manual feed and an ordinary compact layout viable. A move preserves paid inventory and work exactly once.

## The only utility pieces needed for the first plate

| Piece | Job | How it arrives |
| --- | --- | --- |
| Boiler | Turns fuel and water into up to 120 steam/min | Upgrade one hearth with six bronze |
| Bronze pipe | Carries either water or steam in a run | Two bronze make four starter sections. One section connects the adjacent crusher |
| Shore intake | Supplies 1 L/min straight to one boiler | Optional after the copper trial. Trial cost two fresh bronze and two planks. Keep the pail |
| Steam turbine | Turns 120 steam/min into 32 power per step at full demand | Electrical Theory. One complete machine with included flywheel |
| Insulated cable | Carries electricity between local machines | Use the early insulated tin cable. Trial one tin wire and one resin for one short section. Include a paid short connection in the build preview |

The crusher, hammer and bender are production machines. The boiler's gauge, branch fittings and electrical protection come with their hosts. No custom valve, pressure setting, battery, pump controller or pole recipe is required. Basic Mechanics can include the intake as a convenience. Wire the first turbine and bender with Steam-made parts. Show cable for the connection separately from cable already used inside each recipe.

## Operating rules shared by the three plans

| Situation | Default result |
| --- | --- |
| No valid work | A hot boiler waits at zero consumption. An idle turbine draws no steam. A full machine stops asking for power. |
| One crusher and one hammer | Six ore and six strokes per minute use 72 + 48 steam. One hot boiler sustains both. |
| Two crushers | A combined request of 144 shares 120 proportionally. Each runs at five ore/min. |
| One plate ordered | A ready bender gets the next 10-second turn. Reserve all 120 steam/min for the turbine. Mechanical progress is retained. Release the turn when the plate completes. |
| Both lines have continuous orders | Alternate 10 seconds of electrical work with 10 seconds of mechanical work. Skip an empty turn immediately. One crusher and one bender then average three ore and three plates per minute. Two benders take alternate electrical turns. |
| Supply disappears | Preserve the current work and turn. Stop charging when service stops. A blocked order releases its turn so other eligible work continues. Canceling returns only unconsumed stock. |
| Throughput is too low | Build a second independent boiler and water feed for the turbine. The same two machines can now deliver six ore and six plates per minute. Reuse the same placement tools. |

For the starter test use one boiler per steam network, one turbine per local electrical network, one direct water feed per boiler. Preview a separate line if a connection would merge sources. A player can build any number of these independent workshops. That constraint makes troubleshooting predictable. Lift it only when a shared header or substation is worth adding.

### Meter example

> **Bender · Pressing 6/10 s**
>
> Turbine supplying 32/32 · Boiler supplying 120/120 per minute
>
> Crusher waiting 4 s · Work saved

A connected machine waiting for a turn is healthy. A missing pipe, exhausted fuel drawer or blocked output has its own message. A waiting player can pin the route from the machine and walk it. Later, a copy of the same gauge can sit beside the workshop sign. A steady light and captions are alternatives to a completion whistle.

## Generation choices beyond the workshop

Start with only one electricity source. Introduce a second when siting or fuel logistics produces a meaningful decision. Each option below is a separate extension. Existing numerical anchors are in [Volume 05](05-industry.md).

| When justified | Complete equipment | Why choose it | Constraint and fallback |
| --- | --- | --- | --- |
| LV remote pit | Small fuel generator at 32/step | Carry processed fuel to run a remote drill without a steam line | A delivered fuel container must outlast its delivery interval. Keep local steam as an alternative |
| LV storage experiment | Solar rack at up to 16/step plus battery | A quiet supplement where the site has sky access | Two racks can meet one 32 load at peak. A cabinet fills gaps. Preview effective daylight and reserve minutes |
| MV refinery | Liquid or gas set at 128/step, or four connected bays at 512 | Use refinery products and prioritize surplus gas | Feed from a tank with a reserve floor. Never rely on the generator to power its own cold start |
| MV steam district | 480 steam/min turbine at 128/step | Upgrade a working boiler house, add condensate return | Two bronze lines or a larger header. Allow warm standby |
| Regional alternatives | Prefab wind, run-of-river hydro or geothermal station | Make windy ridges, water drops or vent sites valuable factory locations | Site preview reports expected and minimum yield. Defer terrain flooding, weather simulation and custom turbines |
| HV to EV | Scaled fuel station or optional enclosed fission station | Compare constant deliveries with a serviced cooling loop | Budget more than 2,048 gross for the EV load and its services. A stopped cooler suspends generation safely |
| EV through IV | Multi-bay industrial stations and storage yards | Separate continuous services from furnace peaks | A dedicated starter reserve powers pumps and controls first. Both conventional and fission paths remain available |
| LuV through UEV | Prefabricated fusion plant with cold loop and startup bank | Large power exports in return for a substantial ignition charge | Keep conventional generation until the new station supplies its own services. Show net export and time to charge |
| UHV through MAX | Solar collector fleet and receivers | Let several destinations compete for a finite shared supply | Each collector is counted once. Reserve navigation and cooling before approving a forge order |
| Ark | Independent plant, service battery and test switch | Prove the ship can disconnect and leave Sol | Test on local power without spending sealed departure fuel. Departure remains player-confirmed |

**Example expansion tests.** Five four-bay 512 stations offer 2,560 gross. A 2,048 assembler leaves 512 for auxiliaries and losses with rated transformers. Four stations exactly match the assembler and leave no margin. A 32/step workshop using an optional 16/step solar rack for ten seconds draws 3,200 energy from its battery during those ten seconds. A battery stores prior surplus and never creates energy. Add a local multiple-source bus before enabling this combination.

## Keep the model small

Use one count of available supply and eligible jobs per connected workshop. A working line never needs moving fluid particles, pressure waves, AC circuits, world-scale weather or per-bolt simulation. The authoritative record holds water, fuel credit, committed input, partial work, turn and unique receipt. Rebuild connections after edits. At 20 steps per second a minute contains 1,200 steps. Keep sub-unit balances through saves. Machine visuals reflect delivered work.

**Acceptance run.** Start empty. Earn the copper trial, refill by hand, add an intake, press a plate, leave two orders running, cut the line mid-press, save, reload and reconnect. Check one receipt per product and no duplicated fuel. Run again with one and two boilers. A new player should explain the difference by watching the workshop and reading a single gauge. If they need a spreadsheet, improve the gauge before adding another generator.
