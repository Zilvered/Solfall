# Fluid transport

**Proposal for a first solo release.** The player's first choice is where to put the workshop. A pail frees the player to build anywhere. An intake makes water delivery automatic. Both use the same boiler.

## Ship one water route

1. Carry a full 4 L pail and fill the boiler directly. The first copper trial requires only the steam connection. A boiler at full output uses 1 L/min, so a full charge gives four minutes of water at that rate.
2. Place a complete passive intake on a freshwater bank. Drag one bronze pipe from the intake to the boiler's water port. Reuse the steam pipe placement tool. A water drop or steam plume at the starting port identifies the service. Show any incompatible connection before charging materials. Crossing lines stay separate.
3. The shore intake supplies 1 L/min without grid power. The bronze run can carry 4 L/min water or 240 steam units/min on separate connections. The intake can sustain one boiler producing 120 steam units/min. A bigger pipe alone cannot increase supply.
4. Read the boiler's existing panel to see water stored, actual inflow and demand. Select a fault to highlight the broken connection. When the pipe is removed, the boiler draws down its remaining water. Retain the cooled refill procedure if it runs dry.

Keep the first route direct. Store water in the boiler. Limit delivery to available supply, pipe capacity and free boiler space. A full boiler accepts only what it spends in the same step. With an empty boiler, fill before ignition. Only steam branches in the [first workshop](utilities.md). No separate tank, junction editor, pipe inventory, lift calculation or pressure simulation is needed. Relocating the intake or replacing the pipe leaves the boiler's contents intact.

**Release check.** Finish the first steam trial with the pail alone. Sustain a loaded boiler from the shore, disconnect it with 2 L remaining, save and reload, and verify two minutes of full-rate water remain. Reconnect before empty and verify the level holds steady. A mistaken steam connection spends nothing.

## Optional later projects

Add each feature only when there is a production problem worth solving. Preserve working starter routes.

| Problem | Possible extension |
| --- | --- |
| A new workshop sits above the river | Snap in a complete 4 L/min steam pump with 8 m lift. Preview the highest crest before building. A route rising 11 m needs a second stage or a lower crossing. At full flow the pump uses 12 steam units/min. |
| Several machines share supply | Add equal sharing, a reserve tank and optional overflow outlet. A 20 L tank feeding a 2 L/min deficit lasts ten minutes. |
| A refinery has parallel products | Lock each line and tank to one liquid or gas. Stop a batch when an output is full. Move existing stock to compatible storage before changing service. |
| A furnace needs cooling | Drag supply and hot return together. If the return fills, pause the furnace and highlight the obstruction. |
| A casting hall needs molten metal | Use a short heated trough or ladle. Reheat a solid charge or recover it for remelting. |
