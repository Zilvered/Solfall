// Walk the opening with whole strikes, keeping surplus ore in the pack.
// No save editing, direct placement or simulation commands.
import assert from 'node:assert/strict';
import { withGame } from './session.mjs';

const layout = Number(process.argv.slice(2).find(arg => arg !== '--small') ?? 0);
if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
// Both helpers load field-kit, which reads the pack scale at import time.
const { controls, packSlot, stockOpening } = await import('./field-kit.mjs');
const { collect, craft, face, machine, selectJob, steamParts } = await import('./progress/kit.mjs');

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

  const job = (id, name) => selectJob(game, id, name);

  async function batch(id, pattern) {
    const s = await look(id);
    assert.match(s.field.workshop.batch ?? '', pattern, s.field.message);
    const after = await press('G');
    assert.match(after.field.message, /Loaded|Made/);
    return after;
  }

  async function click(pointer, button = 'left') {
    await game.perform({ op: 'step', frames: 2, pointer, [button]: true });
    return step(2);
  }

  // Exercise a new player's first load and collection using the actual panel.
  // The later machines still exercise the keyboard shortcuts.
  async function openHearth(id) {
    await look(id);
    const opened = await click([0.5, 0.5], 'right');
    assert.ok(opened.console.open && opened.field.hud.packVisible);
  }

  async function reserveCasing(locked) {
    const pack = (await press('Tab')).field.pack;
    const slot = pack.slots.find(([, item]) => item === 'Bronze casing');
    assert.ok(slot && slot[2] !== locked, 'Expected a casing to toggle');
    await game.perform({ op: 'step', frames: 3, pointer: packSlot(slot[0]) });
    const changed = (await press('L')).field.pack;
    assert.equal(changed.slots.find(([i]) => i === slot[0])[2], locked,
      'Expected Bronze casing lock toggle at slot ' + slot[0] + ', got ' + JSON.stringify(changed.slots));
    await press('Escape');
  }

  const start = await stockOpening(game, layout);
  assert.ok(start.hidden && start.low);
  assert.equal(start.field.wear, 8);
  await press('J');
  await press('T');
  const bench = start.field.workshop.stations.find(m => m.kind === 'Workbench').id;
  const a = await place('2', 'Hearth', -4, 2);
  const b = await place('2', 'Hearth', -4, -2);
  const empty = await look(a);
  await capture();
  assert.match(empty.field.workshop.batch, /12 Copper ore.*2 Coal.*4 ore left/);
  await openHearth(a);
  const copper = await click([0.84, 0.70]);
  assert.equal(machine(copper, a).input['Copper ore'], 12);
  await capture();
  await press('Escape');
  assert.equal(copper.field.items['Copper ore'], 4);
  assert.equal(copper.field.items.Coal, 6);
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
  let ready = await look(a);
  for (let i = 0; i < 15 && machine(ready, a).output.Copper !== 12; i++) ready = await step(300);
  assert.equal(machine(ready, a).output.Copper, 12);
  await openHearth(a);
  const output = [0.75, 0.13];
  const first = await click(output, 'right');
  assert.equal(first.field.items.Copper, 1);
  assert.equal(machine(first, a).output.Copper, 11);
  assert.doesNotMatch(first.field.objective ?? '', /ready at|ready to collect/i);
  await capture();
  await game.perform({ op: 'step', frames: 2, pointer: output, left: true, keys: ['Shift'] });
  assert.equal((await step(2)).field.items.Copper, 12);
  await press('Escape');

  await look(bench);
  for (let i = 0; i < 2; i++) await press('Next');
  assert.equal((await press('C')).field.items['Water pail'], 1);
  await press('Next');
  await capture();
  assert.equal((await batch(bench, /16/)).field.items['Bronze blend'], 16);
  await job(a, 'Cast bronze');
  const cast = await batch(a, /16 Bronze blend.*2 Coal/);
  assert.equal(cast.field.items.Coal, 3);
  await press('R');
  await step(120, ['Shift', 'D']);
  await aim(19, -0.45, 0);
  assert.equal((await press('C')).field.items['Water (L)'], 4);
  await press('R');
  await collect(game, a, 'Bronze', 16);

  // A blocked retrofit must leave the original hearth visible and intact.
  const mechanical = await steamParts(game, bench);
  await reserveCasing(true);
  await look(b);
  await press('B');
  const denied = await press('3');
  assert.match(denied.field.workshop.instructions, /Unlock Bronze casing/);
  const refused = await press('E');
  assert.equal(machine(refused, b).kind, 'Hearth');
  assert.deepEqual(refused.field.items, denied.field.items);
  await capture();
  await press('Escape');
  await reserveCasing(false);
  await look(b);
  await press('B');
  const preview = await press('3');
  assert.match(preview.field.workshop.instructions, /Retrofit hearth/);
  assert.match(preview.field.workshop.instructions, /Ready to retrofit/);
  assert.equal(machine(await press('E'), b).kind, 'Boiler');
  await look(b);
  await press('C');
  const crusher = await place('4', 'Steam crusher', 4, -2);
  const short = await look(mechanical);
  assert.match(short.field.objective, /Mechanical bench.*Bronze pipe.*Craft/);
  assert.match(short.guide.following, /Mechanical bench.*Bronze pipe.*Craft/);
  await capture();
  await craft(game, 'Bronze pipe', 1, 4);
  const pipe = await game.state();
  assert.match(pipe.field.objective, /X at the boiler.*E at the crusher/);
  assert.equal(pipe.field.items['Bronze pipe'], 4);
  assert.equal(pipe.field.items.Bronze, 2);
  await look(b);
  await press('X');
  await look(crusher);
  const linked = await press('E');
  assert.equal(linked.field.workshop.links, 1, linked.field.message);
  assert.match(linked.field.objective, /Steam crusher.*Crush copper.*Add one copper ore/);
  await batch(crusher, /1 Copper ore/);
  await capture();
  for (let i = 0; i < 26 && !machine(await game.state(), crusher).running; i++) await step(300);
  await collect(game, crusher, 'Crushed copper', 2);
  await job(a, 'Smelt crushed copper');
  await batch(a, /2 Crushed copper/);
  const done = await collect(game, a, 'Copper', 2);
  assert.equal(done.field.items.Copper, 2);
  assert.equal(done.field.items['Copper ore'], 3);
  assert.equal(done.field.items['Iron ore'], 1);
  assert.equal(done.field.items.Coal, undefined);
  assert.equal(done.field.items.Wood, start.field.items.Wood - 1);
  assert.equal(done.field.workshop.batch, null);
  assert.equal((await press('J')).guide.chapter, 'Industry');
  await capture();
  console.log('First steam batch passed', layout, done.frame, done.field.items);
}, { layout });
