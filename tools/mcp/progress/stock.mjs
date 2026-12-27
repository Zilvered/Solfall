// Replenish steel and copper after the final studies, without spending the
// iron reserved for a temporary steam hammer.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, collect, face, feed, machine } from './kit.mjs';

export async function stock(game) {
  const { press } = controls(game);
  const start = await press('R');
  const { items, workshop } = start.field;
  function station(kind) {
    const m = workshop.stations.find(s => s.kind === kind);
    assert.ok(m, 'Missing ' + kind);
    return m.id;
  }
  const lab = machine(start, station('Research bench'));
  assert.equal(lab.produced, 7, 'Start from automation.sav');
  assert.match(lab.status, /Coils 0\/6/);
  assert.equal(items.Iron, 2);
  assert.equal(items.Copper, 1);
  assert.equal(items['Steel plate'], 2);
  assert.equal(items['Copper wire'], 1);
  const hearth = station('Hearth');
  const furnace = station('Firebrick furnace');

  await feed(game, hearth, 'Smelt iron');
  await collect(game, hearth, 'Iron', 8);
  await feed(game, hearth, 'Char wood');
  await collect(game, hearth, 'Charcoal', 8);
  const loaded = await feed(game, furnace, 'Forge steel');
  assert.deepEqual(machine(loaded, furnace).input, { Charcoal: 8, Iron: 10 });

  // Leave all twelve ingots for the wiremill's live belt to the assembler.
  await feed(game, hearth, 'Smelt copper ore');
  await collect(game, hearth, 'Copper', 11);
  const active = await face(game, furnace);
  assert.ok(machine(active, furnace).running);
  await game.capture();
  await collect(game, furnace, 'Steel', 8);
  const ready = (await press('R')).field.items;
  assert.equal(ready.Iron, items.Iron);
  assert.equal(ready.Steel, 8);
  assert.equal(ready['Steel plate'], items['Steel plate']);
  assert.equal(ready.Copper, 12);
  assert.equal(ready['Copper wire'], 1);
  assert.equal(ready['Iron ore'], items['Iron ore'] - 8);
  assert.equal(ready['Copper ore'], items['Copper ore'] - 11);
  return checkpoint(game, 'stock');
}
