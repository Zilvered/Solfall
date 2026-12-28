// Use the 0.0.2a mill checkpoint with zero food and both retired stacks.
// run() copies it into a fresh hidden valley. Only the game changes that copy.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { checkpoint, face, machine, run, takeOutput } from './progress/kit.mjs';

assert.equal(process.argv.length, 3, 'Usage: node tools/mcp/legacy.mjs <zero-food.sav>');
await run(async function legacy(game) {
  const { press, aim, take } = controls(game);
  const loaded = await game.state();
  const { field } = loaded;
  assert.match(field.message, /Food removed/i);
  assert.ok(!('food' in field));
  assert.deepEqual(field.items, {
    Coal: 56, Fiber: 15, Paper: 2, Plank: 4, Stone: 21, 'Stone pick': 1, Wood: 4,
  });
  // A pre-hotbar save starts with the pick in the pack. Move that actual
  // worn tool into the first hand slot before resuming mining.
  const pack=(await press('E')).field.pack;
  const [slot]=pack.slots.find(([,name])=>name==='Stone pick');
  for (let i=0; i<slot; ++i) await press('Right');
  await game.step(1,['Shift','1']);
  await game.step(2);
  const equipped=await press('E');
  assert.equal(equipped.field.pack.held,'Stone pick');
  assert.equal(equipped.field.wear, 256);
  assert.equal(equipped.field.hud.slots[0].uses, 128);
  assert.deepEqual(loaded.feet, [0, 0, 0]);
  assert.deepEqual(field.workshop.stations.map(m => [m.kind, m.pose]), [
    ['Workbench', [[-4, 0, 0], 0]], ['Hearth', [[-4, 0, 2], 0]],
  ]);
  const hearth = machine(loaded, 3);
  assert.ok(hearth.paused && Math.abs(hearth.progress - 0.31) < 0.0001);
  assert.deepEqual(hearth.input, { Coal: 7, 'Copper ore': 64 });
  assert.deepEqual(hearth.output, {});
  console.log('Restored', field.message, field.items, hearth);
  await game.capture();

  await face(game, hearth.id);
  await press('P');
  const ready = machine(await game.step(240), hearth.id);
  assert.equal(ready.output.Copper, 1);
  assert.equal(ready.input['Copper ore'], 63);
  await press('P');
  const taken = await takeOutput(game, hearth.id);
  assert.equal(taken.field.items.Copper, 1);
  assert.deepEqual(machine(taken, hearth.id).output, {});
  assert.ok(machine(taken, hearth.id).paused);

  // The former berry patch beside the workbench must allow a paid placement.
  await aim(-4, 0, -2);
  await press('B');
  assert.match((await press('2')).field.workshop.instructions, /Ready to place/);
  const built = await press('E');
  const second = built.field.workshop.stations.at(-1);
  assert.equal(second.kind, 'Hearth', built.field.message);
  assert.deepEqual(second.pose[0], [-4, 0, -2]);
  assert.equal(built.field.items.Stone, field.items.Stone - 8);
  await game.capture();

  // Sprint up the aisle before turning west to clear the saved workbench.
  async function visitCopper() {
    await press('R');
    const sprint = await game.step(75, ['Shift', 'W']);
    assert.ok(Math.abs(sprint.feet[2] + 10) < 0.01, 'Expected 10 m in 1.25 simulated seconds');
    await game.step(60, ['Shift', 'A']);
    const seam = await aim(-8, 0.68, -14);
    assert.equal(seam.field.target, 0);
  }
  await visitCopper();
  await game.capture();

  assert.equal((await take('Copper ore', 64)).field.wear, 320);
  const spent = await take('Copper ore', 128);
  assert.equal(spent.field.items['Stone pick'], undefined);
  assert.equal(spent.field.wear, 0);
  await press('R');
  await face(game, field.workshop.stations.find(m => m.kind === 'Workbench').id);
  await press('V');
  await press('W');
  await take('Stone pick', 1, '1');
  await press('Escape');
  await visitCopper();
  const fresh = await take('Copper ore', 192);
  assert.equal(fresh.field.wear, 64);
  await game.capture();
  await checkpoint(game, 'migrated');
}, process.argv[2]);
