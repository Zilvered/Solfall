// Extend the steel terrace with a permanent water supply and a working LV line.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, collect, connect, craft, face, feed, machine, place } from './kit.mjs';
import { installMachine } from './industrial.mjs';
import { water } from './water.mjs';

export async function plate(game) {
  const { press } = controls(game);
  const { items, workshop } = (await game.state()).field;
  assert.equal(items.Steel, 32, 'Start from steel.sav');
  const bench = workshop.stations.find(m => m.kind === 'Workbench').id;
  const boiler = workshop.stations.find(m => m.kind === 'Boiler').id;
  const crusher = workshop.stations.find(m => m.kind === 'Steam crusher').id;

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

  // Reuse the four planks and two stone reclaimed during the six-hearth run.
  // The west aisle can take this bench after the furnaces have finished.
  await press('R');
  const mechanical = await place(game, 'Mechanical bench', -2, 2);
  const rebuilt = await face(game, mechanical);
  assert.equal(rebuilt.field.items.Plank ?? 0, items.Plank - 4);
  assert.equal(rebuilt.field.items.Stone ?? 0, items.Stone - 2);
  await water(game);
  // Reserve one iron and two drawn wires for the new engineering bench.
  const hearth = workshop.stations.find(m => m.kind === 'Hearth').id;
  await feed(game, hearth, 'Smelt iron');
  await collect(game, hearth, 'Iron', 1);
  await feed(game, hearth, 'Smelt copper ore');
  await collect(game, hearth, 'Copper', 1);
  await face(game, bench);
  await craft(game, 'Plank', 1, 4);
  await craft(game, 'Paper', 1, 2);
  await craft(game, 'Bronze pipe', 1, 4);
  await feed(game, crusher, 'Grind coal');
  await collect(game, crusher, 'Coal dust', 1);

  // One boiler can run both machines together. Start plates before wire
  // so the first 20 plates finish between the copper and tin batches.
  await north();
  const hammer = await place(game, 'Steam hammer', 4, -4, '6');
  await east();
  assert.equal((await connect(game, boiler, hammer, 'Steam pipe', north)).sections, 1);
  await feed(game, hammer, 'Hammer plate');
  await east();
  const mill = await place(game, 'Steam wiremill', 2, -2, '7');
  assert.equal((await connect(game, boiler, mill, 'Steam pipe')).sections, 1);
  const active = await feed(game, mill, 'Draw copper');
  assert.ok(machine(active, mill).running && machine(active, hammer).running);
  await game.capture();
  await collect(game, mill, 'Copper wire', 28);
  await feed(game, mill, 'Draw tin');
  await north();
  await collect(game, hammer, 'Steel plate', 20);
  await feed(game, hammer, 'Forge rods');
  await east();
  await collect(game, mill, 'Tin wire', 20);
  await north();
  await collect(game, hammer, 'Steel rod', 14);

  await press('R');
  const engineer = await installMachine(game, 'Engineering bench', -4, -2);
  const available = await face(game, engineer);
  assert.equal(available.field.items['Copper wire'], 26);
  await craft(game, 'Tin cable', 20);
  await craft(game, 'Graphite', 5, 4);
  await craft(game, 'Magnetic rod', 4);
  await craft(game, 'Resistor', 1, 4);
  await craft(game, 'Board', 2);
  await craft(game, 'Basic circuit', 2);
  await craft(game, 'Motor', 4);
  await craft(game, 'LV hull', 2);
  await craft(game, 'Rotor');
  await craft(game, 'Piston');
  const ready = await checkpoint(game, 'components');
  assert.equal(ready.field.items.Steel, 5);
  assert.match(ready.field.objective, /Build the LV turbine/);

  // Reuse the hammer bay and its refunded pipe. Walk behind the turbine
  // to install the bender and reach both ends of its power cable.
  await north();
  await face(game, hammer);
  await press('K');
  const turbine = await place(game, 'LV turbine', 4, -4, '9');
  await east();
  assert.equal((await connect(game, boiler, turbine, 'Steam pipe', north)).sections, 1);
  await press('R');
  await game.step(82, ['W']);
  await game.step(62, ['D']);
  const bender = await place(game, 'LV bender', 6, -4, '9', 'Next');
  assert.equal((await connect(game, turbine, bender, 'LV cable')).sections, 1);
  assert.match((await game.state()).field.objective, /Right-click the LV bender.*add one steel ingot/);
  const loaded = await feed(game, bender, 'Press plate');
  assert.equal(loaded.field.items['Steel plate'] ?? 0, 0);
  assert.equal(machine(loaded, bender).input.Steel, 5);
  const powered = await game.step(300);
  assert.match(machine(powered, turbine).status, /Supplying 32 LV/);
  assert.ok(machine(powered, bender).running && machine(powered, bender).progress > 0);
  assert.match(powered.field.objective, /Pressing the first electric plate/);
  await game.capture();
  if (powered.field.demo) {
    const first = await game.step(300);
    assert.equal(machine(first, bender).produced, 1);
    assert.match(first.field.message, /Demo complete/);
    await game.capture();
  }
  await collect(game, bender, 'Steel plate', 1);
  const end = await checkpoint(game, 'electric');
  assert.equal(machine(end, bender).produced, 1);
  assert.equal(end.field.items.Steel, 4);
  assert.equal(end.field.items['Steel plate'], 1);
  assert.match(end.field.objective, end.field.demo
    ? /First plate complete.*Keep building/
    : /workbench.*Mechanical samples/i);
  await game.capture();

  // Remove the machine, then reload the earned plate and the powered workshop.
  const removed = await press('K');
  assert.ok(!removed.field.workshop.stations.some(m => m.id === bender), removed.field.message);
  let restored = await press('F9');
  for (let i = 0; i < 120 && restored.saves.busy; i++) restored = await game.step(1);
  assert.ok(!restored.saves.busy && !restored.saves.recovery, restored.field.message);
  assert.equal(restored.saves.restores, end.saves.restores + 1);
  assert.deepEqual(restored.field.items, end.field.items);
  assert.equal(machine(restored, bender).produced, 1);
  assert.equal(restored.field.workshop.links, end.field.workshop.links);
  assert.equal(restored.field.objective, end.field.objective);
  if (end.field.demo) {
    assert.equal(restored.field.demo, true);
    assert.doesNotMatch((await game.step(18)).field.message, /Demo complete/);
    const { guide } = await press('J');
    assert.equal(guide.chapter, 'Industry');
    assert.ok(guide.done && guide.title === 'Electric plate');
    assert.match(guide.action, /stays open/);
    await game.capture();
    await press('Escape');
  }
}
