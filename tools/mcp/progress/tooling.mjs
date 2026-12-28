// Reuse the crusher bay for one batch of rods, then reclaim the bender's
// motors, circuit and power cable to run a drill at each deposit.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, collect, connect, craft, face, feed, machine, place } from './kit.mjs';

export async function tooling(game) {
  const { press } = controls(game);
  const start = await press('R');
  const { items, workshop } = start.field;
  const id = kind => workshop.stations.find(m => m.kind === kind).id;
  assert.equal(items.Steel, 8, 'Start from stock.sav');
  const crusher = id('Steam crusher');
  await face(game, crusher);
  await press('K');
  const hammer = await place(game, 'Steam hammer', 4, 2, '6');
  // The wiremill obscures the boiler from spawn. Step into the east aisle.
  await press('R');
  await game.step(28, ['D']);
  const steam = await connect(game, id('Boiler'), hammer, 'Steam pipe');
  assert.equal(steam.sections, 2);
  await feed(game, hammer, 'Forge rods');
  const rods = await collect(game, hammer, 'Steel rod', 2);
  assert.equal(rods.field.items.Steel, 7);
  await press('K');

  // Use the same clear aisle as the original turbine installation.
  await press('R');
  await game.step(82, ['W']);
  await game.step(62, ['D']);
  const bender = id('LV bender');
  const loaded = await feed(game, bender, 'Press plate');
  assert.equal(machine(loaded, bender).input.Steel, 7);
  await collect(game, bender, 'Steel plate', 7);
  const dismantled = await press('K');
  assert.ok(!dismantled.field.workshop.stations.some(m => m.id === bender));
  assert.equal(dismantled.field.items['Steel plate'], 11);
  assert.equal(dismantled.field.items.Motor, 2);
  assert.equal(dismantled.field.items['Basic circuit'], 2);
  assert.equal(dismantled.field.items['Tin cable'], 6);

  await press('R');
  await face(game, id('Engineering bench'));
  await craft(game, 'Plank', 1, 4);
  await craft(game, 'Belt section', 1, 8);
  await craft(game, 'Drill head');
  const ready = await press('Tab');
  assert.equal(ready.field.items['Steel plate'], 8);
  assert.equal(ready.field.items.Firebrick, 8);
  assert.equal(ready.field.items['LV hull'], 1);
  assert.ok(ready.field.items.Plank >= 4);
  assert.equal(ready.field.items.Copper, 12);
  assert.ok(ready.pack && ready.field.pack.slots.some(([, name]) => name === 'Drill head'));
  await game.capture();
  await press('Escape');
  await checkpoint(game, 'tooling');
}
