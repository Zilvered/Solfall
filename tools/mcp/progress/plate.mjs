// Extend the steel terrace with a permanent water supply and a working LV line.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, face, feed, machine } from './kit.mjs';
import { water } from './water.mjs';

export async function plate(game) {
  const { press, aim } = controls(game);
  const { items, workshop } = (await game.state()).field;
  assert.equal(items.Steel, 32, 'Start from steel.sav');
  const bench = workshop.stations.find(m => m.kind === 'Workbench').id;
  const boiler = workshop.stations.find(m => m.kind === 'Boiler').id;
  const crusher = workshop.stations.find(m => m.kind === 'Steam crusher').id;

  async function craft(item, batches = 1, yieldPerBatch = 1) {
    let s = await game.state();
    const before = s.field.items[item] ?? 0;
    // Only match the output in the header. The bill may also name this item.
    const selected = () => s.field.workshop.instructions.split('·')[0].trim()
      .endsWith(yieldPerBatch + ' ' + item);
    for (let i = 0; i < 21 && !selected(); i++) s = await press('Next');
    assert.ok(selected(), 'Cannot select ' + item);
    for (let i = 0; i < batches; i++) s = await press('E');
    assert.equal(s.field.items[item], before + batches * yieldPerBatch, item + ' · ' + s.field.message);
  }

  async function place(kind, x, z, ...keys) {
    await aim(x, 0, z);
    let s = await press('B');
    for (const key of keys) s = await press(key);
    assert.equal(s.field.workshop.building, kind);
    assert.match(s.field.workshop.instructions, /Ready to place/);
    const built = await press('E');
    const m = built.field.workshop.stations.at(-1);
    assert.equal(m.kind, kind, built.field.message);
    assert.deepEqual(m.pose[0], [x, 0, z]);
    return m.id;
  }

  async function connect(from, to, kind, approach) {
    await face(game, from);
    await press('X');
    if (approach) await approach();
    await face(game, to);
    const s = await press('E');
    const route = s.field.workshop.routes.find(r => r.from === from && r.to === to);
    assert.equal(route?.kind, kind, s.field.message);
    assert.equal(route.sections, 1);
  }

  // The wiremill blocks the diagonal view. Use opposite aisles to reach
  // both ends of the pipe and keep the source selected while walking.
  async function east() {
    await press('R');
    await game.step(28, ['D']);
  }
  async function north() {
    await press('R');
    await game.step(44, ['W']);
  }

  async function collect(id, item, count) {
    let s = await face(game, id);
    const before = s.field.items[item] ?? 0;
    // Check halfway through each ten-second cycle. Return the surplus
    // before it becomes another plate, then switch jobs on an empty machine.
    for (let i = 0; i < count * 2 && (machine(s, id).output[item] ?? 0) < count; i++) {
      assert.ok(machine(s, id).running, machine(s, id).status);
      s = await game.step(300);
    }
    assert.equal(machine(s, id).output[item], count, item);
    if (Object.keys(machine(s, id).input).length) await press('U');
    s = await press('Z');
    assert.equal(s.field.items[item], before + count, s.field.message);
    console.log('Collected', item, count, s.frame);
  }

  await water(game);
  await face(game, bench);
  await craft('Plank', 1, 4);
  await craft('Paper', 1, 2);
  await craft('Bronze pipe', 1, 4);
  await feed(game, crusher, 'Grind coal');
  await collect(crusher, 'Coal dust', 1);

  // One boiler can run both machines together. Start plates before wire
  // so the first 20 plates finish between the copper and tin batches.
  await north();
  const hammer = await place('Steam hammer', 4, -4, '6');
  await east();
  await connect(boiler, hammer, 'Steam pipe', north);
  await feed(game, hammer, 'Hammer plate');
  await east();
  const mill = await place('Steam wiremill', 2, -2, '7');
  await connect(boiler, mill, 'Steam pipe');
  const active = await feed(game, mill, 'Draw copper');
  assert.ok(machine(active, mill).running && machine(active, hammer).running);
  await game.capture();
  await collect(mill, 'Copper wire', 26);
  await feed(game, mill, 'Draw tin');
  await north();
  await collect(hammer, 'Steel plate', 20);
  await feed(game, hammer, 'Forge rods');
  await east();
  await collect(mill, 'Tin wire', 20);
  await north();
  await collect(hammer, 'Steel rod', 14);

  await press('R');
  await face(game, bench);
  await craft('Tin cable', 20);
  await craft('Graphite', 5, 4);
  await craft('Magnetic rod', 4);
  await craft('Resistor', 1, 4);
  await craft('Board', 2);
  await craft('Basic circuit', 2);
  await craft('Motor', 4);
  await craft('LV hull', 2);
  await craft('Rotor');
  await craft('Piston');
  const ready = await checkpoint(game, 'components');
  assert.equal(ready.field.items.Steel, 5);
  assert.match(ready.field.objective, /powered LV bender/);

  // Reuse the hammer bay and its refunded pipe. Walk behind the turbine
  // to install the bender and reach both ends of its power cable.
  await north();
  await face(game, hammer);
  await press('Q');
  const turbine = await place('LV turbine', 4, -4, '9');
  await east();
  await connect(boiler, turbine, 'Steam pipe', north);
  await press('R');
  await game.step(82, ['W']);
  await game.step(62, ['D']);
  const bender = await place('LV bender', 6, -4, '9', 'Next');
  await connect(turbine, bender, 'LV cable');
  const loaded = await feed(game, bender, 'Press plate');
  assert.equal(loaded.field.items['Steel plate'] ?? 0, 0);
  assert.equal(machine(loaded, bender).input.Steel, 5);
  const powered = await game.step(300);
  assert.match(machine(powered, turbine).status, /Supplying 32 LV/);
  assert.ok(machine(powered, bender).running && machine(powered, bender).progress > 0);
  await game.capture();
  await collect(bender, 'Steel plate', 1);
  const end = await checkpoint(game, 'electric');
  assert.equal(machine(end, bender).produced, 1);
  assert.equal(end.field.items.Steel, 4);
  assert.equal(end.field.items['Steel plate'], 1);
  assert.match(end.field.objective, /Research and orders/);
  await game.capture();

  // Remove the machine, then reload the earned plate and the powered workshop.
  const removed = await press('Q');
  assert.ok(!removed.field.workshop.stations.some(m => m.id === bender), removed.field.message);
  let restored = await press('F9');
  for (let i = 0; i < 120 && restored.saves.busy; i++) restored = await game.step(1);
  assert.ok(!restored.saves.busy && !restored.saves.recovery, restored.field.message);
  assert.equal(restored.saves.restores, end.saves.restores + 1);
  assert.deepEqual(restored.field.items, end.field.items);
  assert.equal(machine(restored, bender).produced, 1);
  assert.equal(restored.field.workshop.links, end.field.workshop.links);
  assert.equal(restored.field.objective, end.field.objective);
}
