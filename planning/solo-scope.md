# A finishable first Solfall

**Planning constraint.** One first-time solo developer, aiming for one to two years. That is a scope target, not a delivery guarantee. The design library describes a much larger game. Distinguish the playable test, a possible small release and the longer campaign before promising any feature. No implementation has been requested.

## The first playable test stays small

One offline player in one low-poly valley. Start with empty hands, put a workshop by water and choose how to arrange the machines. Prove placement, material recovery, basic research, shared steam, automatic water, one electrically pressed plate and a reliable save. Use one prepared seed for the first tests and vary deposits later. A few floors, walls, roofs and a sign are enough to let people make it their own. First-person movement, a terrain preview and simple silhouettes should be legible before detail work.

Use the [utility proposal](../design/utilities.md). Give every machine one useful preset and a clear footprint. Only add an attachment when it changes what the player can do. Build a short, readable conveyor connection before trucks, trains or dispatch systems. Prefer a handful of complete, working recipes over a broad catalog with placeholder outputs.

## Pick a finish line after the test

| Choice | What the player finishes | Production risk |
| --- | --- | --- |
| A · Workshop demo | Power a bender, hang the first plate and keep a workshop running through an unattended order | Smallest public test. Call it a demo. The escape campaign remains ahead |
| B · One-valley escape | Supply a launch site from the player's factories, prove independent power and leave Sol in a brief authored departure | Recommended candidate for a complete first game. Compresses the campaign and requires a separate story decision |
| C · Full industrial campaign | Build the fleet, orbital shipyard and walkable Ark across all sixteen chapters | Long-term vision. Unsuitable as a one-to-two-year solo commitment |

**Option B is unapproved.** Preserve the complete campaign in the ten volumes. A shorter adaptation could reveal an unfinished escape vessel at the facility. Let the player complete the power, hull and provisioning orders through one dock. Use the same containers, workshop recipes, saved research, switches and utility displays. A short trial disconnects the dock from shore power and tests its own supply. If it fails, name the missing service and allow a retry. Keep the final decision in the player's hands. A view of home, followed by a navigation trace crossing the boundary of Sol, gives a definite ending. Keep a pre-departure save. No flight controls or second world required.

## Time budget to test against actual progress

These are suggested checkpoints, not estimates of measured velocity. Review progress using working builds and fresh-player tests.

| Elapsed development | Evidence to look for | Cut if behind |
| --- | --- | --- |
| Months 1–3 | Place, rotate, connect, dismantle, save and restore a single production line in a small valley | Freeze the terrain, simplify shapes and remove decoration variants |
| Months 4–6 | Empty hands through two copper ingots and the first LV plate. An unfamiliar player can recover from a dry boiler | Simplify recipes and the research screen. Keep the press, recovery and saves |
| Months 7–9 | A short conveyor-fed factory, one unattended order and a rough ending if B is selected | Keep one generator type and a single map. Reuse the same machine art |
| Months 10–12 | Fresh start to chosen endpoint with sound, readable feedback, settings, save recovery and a packaged playtest | If the ending is unproven, release a clearly labeled demo or keep testing |
| Months 13–24 if available | Fix playtest failures, finish the chosen endpoint, benchmark ordinary hardware and add polish | Add one feature at a time only after a complete run. Protect the last quarter for stabilization |

## Scope boundaries

- Keep the feeling of walking through a factory you designed. Give Solfall its own identity through machines that take turns on shared steam, visible handoffs, a first plate that becomes your sign and the ultimate choice to disconnect for departure. Use original art, interface, terminology and story.
- The five world sizes, biome library, mining, optional science and industrial scale remain recorded decisions for the broader design. Do not promise them in the first public test. Defer multiple playable worlds, advanced terrain work, multiplayer, live fleets, planetary weather, hundreds of materials, custom alloy simulation and a full ship interior until a small game is proven.
- Protect save integrity, input remapping, readability, pause, recovery from mistakes and offline play. Test at minimum graphics and without extra shader effects when development is authorized. Benchmark target hardware independently of the developer's PC.
- Each addition needs a player problem, a small test and something to postpone if it fails. Try each order in a single building. Extra districts can confer optional benefits.
