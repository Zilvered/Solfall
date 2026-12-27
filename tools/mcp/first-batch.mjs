// Walk the proposed opening with the actual 13/4/3 ore bill and six coal.
// No save editing, direct placement or simulation commands.
import assert from 'node:assert/strict';
import { controls, stockOpening } from './field-kit.mjs';
import { collect, face, machine } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const layout = Number(process.argv[2] ?? 0);
if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';

await withGame(async game => {
  const { step, capture } = game;
  const { press, aim } = controls(game);
  const look = id => face(game, id);

  async function place(key, name, x, z) {
    await aim(x, 0, z);
    await press('B');
    await press(key);
    const s = await press('E');
    const m = s.field.workshop.stations.find(m =>
      m.kind === name && m.pose[0][0] === x && m.pose[0][2] === z);
    assert.ok(m, name + ' · ' + s.field.message);
    return m.id;
  }

  async function job(id, name) {
    let s = await look(id);
    for (let n = 0; machine(s, id).job !== name && n < 8; n++) s = await press('Next');
    assert.equal(machine(s, id).job, name);
    return s;
  }

  async function batch(id, pattern) {
    const s = await look(id);
    assert.match(s.field.workshop.batch ?? '', pattern, s.field.message);
    const after = await press('G');
    assert.match(after.field.message, /Loaded|Made/);
    return after;
  }

  const start = await stockOpening(game, layout);
  assert.ok(start.hidden && start.low);
  assert.equal(start.field.wear, 26);
  await press('J');
  await press('T');
  const bench = await place('1', 'Workbench', -4, 0);
  const a = await place('2', 'Hearth', -4, 2);
  const b = await place('2', 'Hearth', -4, -2);
  await look(a);
  await capture();
  const copper = await batch(a, /12 Copper ore.*2 Coal.*1 ore left/);
  assert.equal(copper.field.items['Copper ore'], 1);
  assert.equal(copper.field.items.Coal, 4);
  assert.deepEqual((await press('G')).field.items, copper.field.items);
  await look(b);
  assert.deepEqual((await press('G')).field.items, copper.field.items);
  await job(b, 'Smelt tin');
  await press('P');
  const stopped = await press('G');
  assert.match(stopped.field.message, /Resume/);
  assert.deepEqual(stopped.field.items, copper.field.items);
  await press('P');
  await batch(b, /4 Tin ore.*1 Coal/);
  assert.ok(machine(await look(a), a).running);
  assert.ok(machine(await look(b), b).running);
  await capture();
  await collect(game, b, 'Tin', 4);
  await job(b, 'Smelt iron');
  await batch(b, /3 Iron ore/);
  await collect(game, b, 'Iron', 3);
  await collect(game, a, 'Copper', 12);

  await look(bench);
  for (let i = 0; i < 2; i++) await press('Next');
  assert.equal((await press('C')).field.items['Water pail'], 1);
  await press('Next');
  await capture();
  assert.equal((await batch(bench, /16/)).field.items['Bronze blend'], 16);
  await job(a, 'Cast bronze');
  const cast = await batch(a, /16 Bronze blend.*2 Coal/);
  assert.equal(cast.field.items.Coal, 1);
  await press('R');
  await step(120, ['Shift', 'D']);
  await aim(19, -0.45, 0);
  assert.equal((await press('C')).field.items['Water (L)'], 4);
  await press('R');
  await collect(game, a, 'Bronze', 16);

  await look(b);
  await press('B');
  assert.match((await press('3')).field.workshop.instructions, /Retrofit hearth/);
  assert.equal(machine(await press('E'), b).kind, 'Boiler');
  await look(b);
  await press('C');
  const crusher = await place('4', 'Steam crusher', 4, -2);
  await look(bench);
  await press('Next');
  const pipe = await press('C');
  assert.equal(pipe.field.items['Bronze pipe'], 4);
  assert.equal(pipe.field.items.Bronze, 2);
  await look(b);
  await press('X');
  await look(crusher);
  const linked = await press('E');
  assert.equal(linked.field.workshop.links, 1, linked.field.message);
  await batch(crusher, /1 Copper ore/);
  await capture();
  for (let i = 0; i < 26 && !machine(await game.state(), crusher).running; i++) await step(300);
  await collect(game, crusher, 'Crushed copper', 2);
  await job(a, 'Smelt crushed copper');
  await batch(a, /2 Crushed copper/);
  const done = await collect(game, a, 'Copper', 2);
  assert.equal(done.field.items.Copper, 2);
  assert.equal(done.field.items['Copper ore'], undefined);
  assert.equal(done.field.items.Coal, undefined);
  assert.equal(done.field.items.Wood, start.field.items.Wood - 4);
  assert.equal(done.field.workshop.batch, null);
  assert.equal((await press('J')).guide.chapter, 'Industry');
  await capture();
  console.log('First steam batch passed', layout, done.frame, done.field.items);
}, { layout });
