// Give the existing hot boiler a permanent water supply before the LV build.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, craft, face, machine } from './kit.mjs';

export async function water(game) {
  const { press, aim } = controls(game);
  const start = await press('R');
  const { items, workshop } = start.field;
  const boiler = workshop.stations.find(m => m.kind === 'Boiler');
  const bench = workshop.stations.find(m => m.kind === 'Workbench');
  assert.ok(boiler && bench && items.Bronze >= 4 && items.Wood >= 1);
  assert.equal(items['Bronze pipe'], 2);

  // Saw four planks and add four pipe sections to the two from the crusher.
  await face(game, bench.id);
  await craft(game, 'Plank', 1, 4);
  let s = await game.state();
  assert.equal(s.field.items.Plank, (items.Plank ?? 0) + 4);
  await craft(game, 'Bronze pipe', 1, 4);
  s = await game.state();
  assert.equal(s.field.items['Bronze pipe'], 6);

  await press('R');
  await game.step(90, ['Shift', 'D']);
  await aim(16, -0.47, 0);
  await press('B');
  s = await press('9');
  // The demo skips the drill and assembler while cycling stations.
  for (let i = 0; i < 4 && s.field.workshop.building !== 'Shore intake'; i++) s = await press('Next');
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
  const waterLine = wet.field.workshop.routes.find(l => l.from === intake.id && l.to === boiler.id);
  assert.deepEqual(waterLine.faces, ['West', 'East']);
  for (const [index, station, offset] of [[0, intake, -0.87], [1, boiler, 0.94]]) {
    const [x, y, z] = station.pose[0];
    const expected = [x + offset, y + 0.41, z];
    assert.ok(waterLine.ports[index].every((v, axis) => Math.abs(v - expected[axis]) < 0.0001));
  }
  assert.equal(wet.field.items['Bronze pipe'], undefined);
  assert.match(machine(wet, intake.id).status, /Supplying 1 L\/min/);
  await game.capture();
  return checkpoint(game, 'water');
}
