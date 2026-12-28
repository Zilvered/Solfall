// Use only the stock left by the first powered plate. The fourth circuit and
// two spare plates go toward the drill after the three studies finish.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, collect, craft, face, feed, machine } from './kit.mjs';

export async function samples(game) {
  const { press } = controls(game);
  const { items, workshop } = (await game.state()).field;
  const id = kind => workshop.stations.find(m => m.kind === kind).id;
  const bender = id('LV bender');
  const mill = id('Steam wiremill');
  const crusher = id('Steam crusher');
  const hearth = id('Hearth');
  assert.equal(items['Steel plate'], 1, 'Start from electric.sav');
  assert.equal(items.Steel, 4);
  assert.equal(machine(await game.state(), bender).produced, 1);
  await feed(game, bender, 'Press plate');
  await collect(game, bender, 'Steel plate', 4);

  await press('R');
  await feed(game, hearth, 'Smelt glass');
  await collect(game, hearth, 'Glass', 2);
  await feed(game, crusher, 'Grind coal');
  await feed(game, mill, 'Draw copper');
  const ground = await collect(game, crusher, 'Coal dust', 5);
  assert.ok(machine(ground, mill).running);
  await collect(game, mill, 'Copper wire', 24);

  await face(game, id('Workbench'));
  await craft(game, 'Plank', 1, 4);
  await craft(game, 'Paper', 2, 2);
  await craft(game, 'Mechanical sample', 3, 4);
  await face(game, id('Mechanical bench'));
  await craft(game, 'Copper cable', 3);
  await craft(game, 'Glass pane', 2, 2);
  // Clear the aisle to the original furnace for the next steel order.
  const reclaimed = await press('K');
  assert.equal(reclaimed.field.items.Plank, (items.Plank ?? 0) + 8);
  await face(game, id('Engineering bench'));
  await craft(game, 'Graphite', 2, 4);
  await craft(game, 'Resistor', 2, 4);
  await craft(game, 'Board', 4);
  await craft(game, 'Basic circuit', 4);
  await craft(game, 'Electrical sample', 3, 4);
  const ready = await game.state();
  assert.equal(ready.field.items['Mechanical sample'], 12);
  assert.equal(ready.field.items['Electrical sample'], 12);
  assert.equal(ready.field.items['Basic circuit'], 1);
  assert.equal(ready.field.items['Steel plate'], 2);
  const pack = await press('Tab');
  assert.ok(pack.pack);
  for (const item of ['Mechanical sample', 'Electrical sample']) {
    assert.ok(pack.field.pack.slots.some(([, name]) => name === item), item);
  }
  await game.capture();
  await press('Escape');
  await checkpoint(game, 'samples');
}
