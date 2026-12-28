// Fund the stock and research only. Build and run an actual LV smelting
// cell through the field controls, including a power cut and a reload.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { checkpoint, industrial, installMachine, storeStack } from './progress/industrial.mjs';
import { connect, face, machine, place, shiftOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { press } = controls(game);
  const small = process.env.SOLFALL_MCP_SMALL === '1' && process.env.SOLFALL_MCP_720 !== '1';
  const header = [0.52, 0.078];
  const row = i => [0.52, small ? 0.154 + i * 0.071 : 0.144 + i * 0.066];
  async function click(pointer) {
    await game.perform({ op: 'step', frames: 2, left: true, pointer });
    return game.step(2);
  }
  const start = await industrial(game, { Pail: 1, Water: 4, RawCopper: 4, Copper: 0 });
  await installMachine(game, 'Workbench', -4, 0);
  const boiler = await installMachine(game, 'Boiler', 0, 4);
  await face(game, boiler);
  const loaded = await press('C');
  assert.equal(loaded.field.items['Water (L)'] ?? 0, 0, loaded.field.message);
  assert.ok(machine(loaded, boiler).input.Coal > 0, loaded.field.message);
  const turbine = await installMachine(game, 'LV turbine', 4, 4);
  const ore = await installMachine(game, 'Industrial storage', 4, -4);
  const furnace = await installMachine(game, 'LV electric furnace', 4, -2);
  await face(game, furnace);
  assert.ok((await press('I')).console.open);
  assert.equal((await click(header)).field.pack.recipeStart, 0);
  await game.capture();
  assert.equal(machine(await click(row(8)), furnace).job, 'Forge steel');
  // Reopening centers the current job, so the two crushed ores are visible.
  assert.equal((await click(header)).field.pack.recipeStart, 2);
  assert.equal(machine(await click(row(7)), furnace).job, 'Smelt crushed tin');
  await click(header);
  assert.equal(machine(await click(row(8)), furnace).job, 'Smelt crushed iron');
  await click(header);
  assert.equal((await press('PageUp')).field.pack.recipeStart, 0);
  assert.equal(machine(await click(row(0)), furnace).job, 'Smelt copper ore');
  await press('Escape');
  const ingots = await installMachine(game, 'Industrial storage', 0, -2);
  assert.equal((await connect(game, boiler, turbine, 'Steam pipe')).sections, 2);
  assert.equal((await connect(game, turbine, furnace, 'LV cable')).sections, 3);
  assert.equal((await connect(game, ore, furnace, 'Belt')).sections, 1);
  assert.equal((await connect(game, furnace, ingots, 'Belt')).sections, 2);
  let s = await storeStack(game, ore, 'Copper ore');
  assert.equal(machine(s, furnace).job, 'Smelt copper ore');
  // The boiler warms for 120 simulated seconds. Do not advance past the
  // whole batch, we need to interrupt an active job before the last ingot.
  await face(game, furnace);
  for (let n = 0; n < 28 && !machine(s, furnace).running; n++) s = await game.step(300);
  assert.ok(machine(s, furnace).running, machine(s, furnace).status);
  assert.match(machine(s, turbine).status, /Supplying 32 LV/);
  assert.ok(machine(s, boiler).running);
  await game.capture();

  await face(game, turbine);
  const stopped = await press('P');
  assert.ok(machine(stopped, turbine).paused);
  s = await game.step(240);
  assert.equal(machine(s, furnace).running, false);
  assert.equal(machine(s, furnace).produced, machine(stopped, furnace).produced);
  assert.equal(machine(s, furnace).progress, machine(stopped, furnace).progress);
  await checkpoint(game, 'F6');
  assert.ok(!machine(await press('P'), turbine).paused);
  const restored = await checkpoint(game, 'F9');
  assert.ok(machine(restored, turbine).paused);
  assert.equal(restored.field.workshop.links, 4);
  assert.equal(machine(restored, furnace).progress, machine(s, furnace).progress);

  await face(game, turbine);
  assert.ok(!machine(await press('P'), turbine).paused);
  s = await face(game, ingots);
  for (let n = 0; n < 6 && machine(s, ingots).output.Copper !== 4; n++) s = await game.step(240);
  assert.equal(machine(s, furnace).produced, 4, machine(s, furnace).status);
  assert.deepEqual(machine(s, ingots).output, { Copper: 4 });
  const belts = s.field.workshop.routes.filter(r => r.kind === 'Belt');
  assert.equal(belts.length, 2);
  for (const belt of belts) {
    assert.equal(belt.transfers, 4);
    assert.deepEqual(belt.cargo, []);
  }
  // Withdraw the finished goods through the real storage grid.
  const opened = await press('I');
  assert.deepEqual(opened.field.pack.storage, [[0, 'Copper', 4]]);
  await game.capture();
  await game.perform({ op: 'step', frames: 2, keys: ['Shift'], left: true, pointer: [0.096, 0.14] });
  s = await game.step(2);
  assert.equal(s.field.items.Copper, start.field.items['Copper ore']);
  assert.deepEqual(machine(s, ingots).output, {});
  assert.ok(!(await press('Escape')).console.open);
  // Reuse the existing power supply and bay. Reach the end of the
  // assembler list, then scroll back and make one gear from one bronze.
  await face(game, furnace);
  assert.equal((await press('K')).field.workshop.links, 1);
  const assembly = await place(game, 'LV assembler', 4, -2, '0', 'Next', 'Next');
  await connect(game, turbine, assembly, 'LV cable');
  await face(game, assembly);
  await press('I');
  await click(header);
  await press('PageDown');
  const last = await press('PageDown');
  assert.equal(last.field.pack.recipeStart, 13); // 22 jobs, nine visible rows
  assert.equal(machine(await click(row(8)), assembly).job, 'Draw tin');
  await click(header);
  const input = { op: 'step', frames: 1, wheel: 1, pointer: header };
  for (let i = 0; i < 4; ++i) await game.perform(input);
  const scrolled = await game.step(2);
  assert.equal(scrolled.field.pack.recipeStart, 9);
  await game.capture();
  // Inspect the recipe with three parts while it is still only a preview.
  const preview = await game.perform({ op: 'step', frames: 3, pointer: row(4) });
  assert.equal(machine(preview, assembly).job, 'Draw tin');
  await game.capture();
  const ready = await click(row(1));
  assert.equal(machine(ready, assembly).job, 'Cut bronze gear');
  const paid = await press('G');
  assert.equal(paid.field.items.Bronze, ready.field.items.Bronze - 1);
  await game.step(600);
  const finished = await game.step(20);
  assert.deepEqual(machine(finished, assembly).output, { 'Bronze gear': 1 });
  assert.equal((await shiftOutput(game)).field.items['Bronze gear'], ready.field.items['Bronze gear'] + 1);
  await press('Escape');
  console.log('LV furnace, power loss, delivery, dropdown scrolling and gear assembly passed', game.sha256, game.cwd);
}, { layout: 0 });
