// Give the existing hot boiler a permanent water supply before the LV build.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, face, machine } from './kit.mjs';

export async function water(game) {
  const { press, aim } = controls(game);
  const start = await press('R');
  const { items, workshop } = start.field;
  const boiler = workshop.stations.find(m => m.kind === 'Boiler');
  const bench = workshop.stations.find(m => m.kind === 'Workbench');
  assert.ok(boiler && bench && items.Bronze >= 4 && items.Wood >= 1);
  assert.equal(items['Bronze pipe'], 2);

  // Saw four planks and add four pipe sections to the two from the crusher.
  let s = await face(game, bench.id);
  async function craft(product) {
    for (let i = 0; i < 21 && !s.field.workshop.instructions.includes(product); i++) {
      s = await press('Next');
    }
    assert.ok(s.field.workshop.instructions.includes(product), s.field.workshop.instructions);
    s = await press('E');
  }
  await craft('4 Plank');
  assert.equal(s.field.items.Plank, (items.Plank ?? 0) + 4);
  await craft('4 Bronze pipe');
  assert.equal(s.field.items['Bronze pipe'], 6);

  if (s.field.food < 10) await press('C');
  await press('R');
  await game.step(90, ['Shift', 'D']);
  await aim(16, -0.47, 0);
  await press('B');
  await press('9');
  for (let i = 0; i < 4; i++) s = await press('Next');
  assert.equal(s.field.workshop.building, 'Shore intake');
  assert.match(s.field.workshop.instructions, /Ready to place/);
  await game.capture();
  s = await press('E');
  const intake = s.field.workshop.stations.at(-1);
  assert.equal(intake.kind, 'Shore intake', s.field.message);
  assert.equal(s.field.items.Bronze ?? 0, items.Bronze - 4);
  assert.equal(s.field.items.Plank, (items.Plank ?? 0) + 2);

  // Select the shore endpoint first. Reset returns to the workshop and
  // preserves the selection, so the far end is still outside arm's reach.
  await face(game, intake.id);
  await press('X');
  await press('R');
  const quote = await face(game, boiler.id);
  assert.equal(quote.field.workshop.source, intake.id);
  assert.match(quote.field.workshop.instructions, /Water pipe.*?\b6 Bronze pipe\b/s);
  const wet = await press('E');
  assert.equal(wet.field.workshop.links, workshop.links + 1, wet.field.message);
  assert.equal(wet.field.items['Bronze pipe'], undefined);
  assert.match(machine(wet, intake.id).status, /Supplying 1 L\/min/);
  await game.capture();
  return checkpoint(game, 'water');
}
