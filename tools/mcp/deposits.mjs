// Only the starting supplies and research are synthetic. Walk to both kinds
// of copper, mine the small seam and build a live drill line on the deep one.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { checkpoint, industrial, installMachine } from './progress/industrial.mjs';
import { connect, face, machine, place } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const demo = process.argv.includes('--first-plate-demo');
await withGame(async game => {
  const { trip, aim, press, take } = controls(game);
  const stock = await industrial(game, { Pick: 1, RawCopper: 0, Pail: 1, Water: 4 }, { demo });
  // The boiler requires an existing bench. Keep it behind both walking routes.
  if (!demo) await place(game, 'Workbench', 0, 4, '1');
  const surface = await trip(...stock.copper);
  assert.notEqual(surface.field.target, null);
  assert.equal((await press('T')).field.pack.held, 'Stone pick');
  await game.capture();
  if (stock.field.quick_gather) {
    for (const total of [64, 128, 160]) await take('Copper ore', total);
    const empty = await press('G');
    assert.equal(empty.field.items['Copper ore'], 160);
    assert.equal(empty.field.wear, 160);
    assert.equal(empty.field.target, null);
  } else {
    const mined = await take('Copper ore', 4, 'C');
    assert.equal(mined.field.wear, 1);
  }

  const x = -42, z = -14;
  const deep = await trip(x, z);
  assert.notEqual(deep.field.target, null, 'Missed the western drill pad at ' + deep.feet);
  assert.notEqual(deep.field.target, surface.field.target);
  assert.equal(deep.field.pack.held, 'Stone pick');
  for (const key of stock.field.quick_gather ? ['C', 'G'] : ['C']) {
    const blocked = await press(key);
    assert.match(blocked.field.message, demo ? /LV drill in full game/ : /LV drill.*Place on this deposit/);
    assert.deepEqual(blocked.field.items, deep.field.items);
    assert.equal(blocked.field.wear, deep.field.wear);
  }
  await game.capture();
  console.log('Surface harvest and drill-only restriction passed', deep.feet);
  if (demo) return;

  const drill = await place(game, 'LV drill', x, z, '9', 'Next', 'Next');
  const storage = await installMachine(game, 'Industrial storage', x + 4, z);
  const boiler = await installMachine(game, 'Boiler', x - 4, z + 4);
  await face(game, boiler);
  assert.equal((await press('C')).field.items['Water (L)'] ?? 0, 0);
  const turbine = await installMachine(game, 'LV turbine', x - 4, z);
  for (const [from, to, kind] of [
    [boiler, turbine, 'Steam pipe'], [turbine, drill, 'LV cable'], [drill, storage, 'Belt'],
  ]) {
    assert.equal((await connect(game, from, to, kind)).sections, 2);
  }
  await aim(x - 2, 1.6, z);
  await game.capture();
  await aim(x + 2, 0.74, z);
  let s = await game.state();
  for (let i = 0; i < 30 && !machine(s, storage).output['Copper ore']; i++) s = await game.step(300);
  assert.ok(machine(s, drill).produced > 0, machine(s, drill).status);
  assert.ok(machine(s, storage).output['Copper ore'] > 0, machine(s, storage).status);
  await game.capture();
  await face(game, drill);
  await press('P');
  const saved = await checkpoint(game, 'F6');
  const loaded = await checkpoint(game, 'F9');
  assert.equal(machine(loaded, drill).produced, machine(saved, drill).produced);
  assert.equal(loaded.field.workshop.links, 3);
  await face(game, drill);
  const removed = await press('K');
  assert.ok(!removed.field.workshop.stations.some(m => m.id === drill), removed.field.message);
  assert.equal((await aim(x, 0.68, z)).field.target, deep.field.target);
  const blocked = await press('C');
  assert.match(blocked.field.message, /LV drill/);
  assert.deepEqual(blocked.field.items, removed.field.items);
  assert.equal(blocked.field.wear, deep.field.wear);
  console.log('Drill output, belt delivery, reload and recovery passed', game.sha256);
}, { layout: 0 });
