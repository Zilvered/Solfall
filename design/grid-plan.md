# The electrical workshop

**Proposal for a solo first release.** A player can lay a cable, press a plate and explain a stalled workshop without opening a control panel. All numbers below are tuning targets. The later grid study is independent of the first release.

## Ship first · one LV workshop

Place the complete steam turbine and bender. Drag insulated cable between their marked sockets. Supports follow the route automatically. The turbine includes its startup flywheel and protection. The first cable needs no cabinet, battery, electrical pump or separate component assembly. A moving stripe, stamped grade and short relay click indicate delivery. Text remains readable without motion, color or sound.

Use one shared power budget per connected LV workshop. A turbine delivers up to 32 per step from 120 steam per minute. The game runs 20 steps per second. Local wiring is lossless. Recommend a compact 50 m layout but defer distance rules. Recount connected devices when wiring changes. Give players the sustained supply and active demand first. Keep packet math in the expanded readout.

| Situation | Player experience |
| --- | --- |
| First plate | Mechanical work yields automatically for one press cycle. One full boiler drives the turbine. The bender draws 32 for 200 steps, consuming 6,400 energy units over 10 seconds, equivalent to 20 steam at steady output. |
| Second bender | The build preview reads “64 requested · 32 available · one at a time.” Finish the running batch, then offer the next machine a turn. |
| Steam shortage | Reserve full supply before running a bender. If supply is cut, the bender pauses and stops drawing energy. Keep its input and progress. Resume when supplied. The flywheel smooths startup and cannot fund continuing work. |
| Disconnected cable | The nearest broken route is marked. Repair restores the connection. A plate in progress keeps its serial and can finish only once. |

Show the supply chain from the stopped machine. For example, selecting the bender illuminates its cable, the turbine and the shared steam branch. The readout says “Crusher using 72 · turbine waiting for the next turn · no steam drawn.” The optional hint explains the [automatic handoff](utilities.md) or suggests a separate boiler. Keep this inspection available without electricity. A simple chain of station readouts is enough for the first version.

**First tests.** Run a plate from a manually filled boiler. Start two benders on one turbine and observe alternating batches. Cut the cable halfway, save, reload and reconnect. Verify progress, one input debit and one output. Charge fuel and steam for actual generation and explicitly modeled idle use only. The workshop still works inside one building.

## Later study · add complexity only when it solves a player problem

- **Short interruptions.** After Electrical Storage research, snap on a battery cabinet. Display stored energy, maximum discharge and runtime under the present shortfall. A cabinet with 19,200 usable units and a 32/step outlet runs one bender for 30 seconds on its own. Charge from surplus. Never charge and discharge a cabinet in the same step.
- **A second district.** Introduce a complete substation when a remote pit needs power. One MV packet carries 128 per step. A four-lane MV set delivers 512 gross. A transformer exchanges four LV packets for one MV packet at equal gross power. The outlet grade still has to match the machine. Refuse an incompatible link in preview and isolate a fault at the affected branch.
- **Long feeders.** If distance creates worthwhile route choices, trial lossless reaches of 50 m at LV, 200 m at MV, 800 m at HV and 3.2 km at EV. Add each section’s distance divided by its reach along the selected supply route. Poles, switches and transformers preserve the running total. Through one reach, delivery is lossless. At two reaches trial a loss of 1/32 of sent power. Four LV packets over 100 m deliver 124. A local battery covers the missing four temporarily. Upgrading the run to MV with short terminal connections can restore 128. Show net delivery in the route preview. Test only simple radial feeders before considering loops.
- **Grid recovery.** A switchboard protects control power and cooling, then transport, production and charging. After a blackout use a reserved battery or the original hand-fed steam turbine to restart controls. Reconnect branches in that order. Offer a forecast of starting the next large job and an optional start delay. Default priorities must work unattended.
- **Departure.** The mature swarm’s 4,294,967,296 gross per step funds exactly two MAX packets before support loads. Schedule a second peak around the first and protect navigation and life support. Test the Ark disconnected from all receivers. Fifteen minutes of essential operation is 18,000 simulation steps. Verify independent generation can also sustain the full launch.
