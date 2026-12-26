# Steam · the first working line

**Planning proposal.** Prioritize one short, reliable solo playthrough. All rates are game balance targets. Only the first three sections belong in the initial build.

## One pail, two ingots

Start empty beside the river. Place two hearths, smelt 12 copper, 4 tin and 3 iron, then make 16 bronze. Keep copper number 13 raw. A single upgrade converts one hearth and six bronze into a complete boiler. Place a crusher for six bronze and two stone. Two bronze buy four pipe sections. Snap one between the machines. Three iron make the pail. Save the remaining two bronze for the bench.

**River → 4 L pail → boiler → one bronze pipe → crusher → second hearth**

Fill the sight glass, add one coal and ignite. During the two-minute warm-up, build the bench or gather more ore. The flywheel turns once connected and supplied. Smelt both crushed pieces. Keep the two receipts linked to the same raw copper. Aim for the first working crusher in 15–30 active minutes. Research hints remain optional.

## The smallest useful network

| Part | Proposed behavior |
| --- | --- |
| Pail | Carries four standard 1 L measures. One fill runs a boiler at full output for four minutes with sufficient fuel. |
| Boiler | At full demand, 1 L water per minute gives 120 steam units per minute. Scale water and fuel to actual output. Warm-up consumes fuel alone. |
| Coal | Each coal covers 240 steam units of fuel cost. A cold ignition spends 120 over two minutes. The first coal can then supply 120 steam. A fresh coal in a hot boiler lasts two full minutes. Preserve partial fuel. |
| Hearth fuel | The other five opening coal cover 40 individual smelts, including the 35 initial operations and two trial pieces. Keep leftover hearth fuel in the hearth firebox, paused while the jacket is fitted. Never duplicate or convert it on a rebuild. |
| River intake | After the trial, snap a complete shore intake to the river. A flat line delivers 1 L/min to one boiler without electricity. Keep the pail as a fallback. |
| Bronze pipe | Separate runs each carry 240 steam/min or 4 L/min of water. Show the fluid name, direction, supply and demand. Keep water and steam separate. |
| Crusher and hammer | Six ore/min at 12 steam each plus six strokes/min at 8 each consume exactly 120 steam/min. Two crushers alone request 144. Share 120 proportionally for five ore/min each. |

For the first build, allow one boiler per steam network. Compute one shared supply and demand total. Draw the connections and animate the machines. Omit moving fluid, pressure, lift, pipe buffers and heat loss. A warm boiler on standby costs zero fuel and water. An explicit shutdown or dry stop resets it to cold. A dry stop closes the fire and exposes a cool-down indicator before service. Missing fuel pauses operation. A blocked vent or full output highlights the obstruction and suspends that machine's demand. Never consume ore twice when service resumes.

## The first electric plate

Electrical Theory unlocks the complete LV turbine. Its flywheel is included. Drag a branch from the steam run to the turbine and run a short insulated cable to the bender. No powered pump or battery is required. A full 120 steam/min delivers 32 energy per step over a lossless local connection. Aim for 50 m or less as a layout example. Distance is unrestricted in the first test. A ready press automatically takes its turn as described in the [shared rules](utilities.md). A proposed ten-second press at 20 steps/s uses 6,400 energy and 20 steam. Show a steel plate with its first-production serial. Aim for 90–150 minutes from spawn.

**Test before expanding.** Complete the opening with six coal, a pail and one pipe. Repeat with the intake. Block the exhaust, stop water, fill the output and reload mid-cycle. Verify correct consumption, one credited pair of ingots and a restart from cold. Run both crushers for a minute. Verify ten ore processed, then request a plate and watch the automatic handoff. No manual valve timing, alternate power supply or district bonus should be needed.

## Later only · the boiler house

- Combine two paid boilers on a 240 steam/min header. A priority branch can reserve turbine supply. Offer a 24-unit accumulator. With one boiler feeding two crushers, it covers the 24/min shortfall for 60 seconds before slowdown.
- A steam intake pump raises up to 4 L/min by 8 m for 12 steam/min at full flow. It scales to 3 steam/min at 1 L/min. Show the shortfall before replacing a passive feed. Prime from the pail after a blackout.
- An MV turbine accepts 480 steam/min for 128 energy per step. Supply it via two full bronze feeds or one larger header. Add an optional condenser returning 0.9 L of warm condensate per 120 steam spent. One LV turbine at full load then needs 0.1 L/min fresh makeup. Divert to a clear exhaust if the return fills.
- A foundry heat exchanger can preheat boiler feed using paid furnace waste heat. Trial a 10% reduction in running fuel while both plants operate. Meter heat once. Keep the steam output ceiling and cold ignition cost unchanged. A bypass reverts to ordinary fuel use when the foundry stops.
