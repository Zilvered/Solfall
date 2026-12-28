// Six hearths share the work. Two fire clay while the others supply bronze,
// iron and charcoal. Retrofitting three of the hearths keeps steel moving.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, craft, face, feed, gatherStock, machine, takeOutput } from './kit.mjs';

export async function steel(game) {
  const { press, aim } = controls(game);
  const start = await press('R');
  const { items, workshop } = start.field;
  assert.ok(items.Stone >= 40 && items.Clay >= 96 && items.Wood >= 64);
  assert.ok(items['Iron ore'] >= 36 && items['Copper ore'] >= 49 && items['Tin ore'] >= 17);
  assert.ok(items.Bronze >= 4 && items.Coal >= 48);
  const bench = workshop.stations.find(m => m.kind === 'Workbench').id;
  const kiln = workshop.stations.find(m => m.kind === 'Hearth').id;

  async function hearth(x, z) {
    await aim(x, 0, z);
    await press('B');
    let plan = await press('2');
    // Normal gathering takes long enough for the starter branches to return.
    // Clear them like a player and check the same bay again before paying.
    if (x === 2 && z === -4 && /Clear the Wood first/.test(plan.field.workshop.instructions)) {
      await press('Escape');
      await gatherStock(game, await aim(1.72, 0.16, -3.3), 'Wood', 12);
      console.log('Cleared regrown branches from the copper hearth bay');
      await aim(x, 0, z);
      await press('B');
      plan = await press('2');
    }
    assert.match(plan.field.workshop.instructions, /Ready to place/);
    const s = await press('E');
    const hearth = s.field.workshop.stations.find(m =>
      m.kind === 'Hearth' && m.pose[0][0] === x && m.pose[0][2] === z);
    assert.ok(hearth, s.field.message);
    return hearth.id;
  }

  async function startJob(id, recipe) {
    const m = machine(await feed(game, id, recipe), id);
    assert.ok(m.running, recipe + ' · ' + m.status);
  }

  async function collect(id, item, count, stop = true) {
    let s = await face(game, id);
    const before = s.field.items[item] ?? 0;
    const cycle = item === 'Steel' ? 1800 : 300;
    const limit = s.frame + cycle * count + 3;
    while ((machine(s, id).output[item] ?? 0) < count) {
      const m = machine(s, id);
      assert.ok(m.running && s.frame < limit, item + ' · ' + m.status);
      const missing = count - (m.output[item] ?? 0);
      const frames = Math.ceil((missing - m.progress) * cycle);
      s = await game.step(Math.max(3, Math.min(300, frames)));
    }
    assert.equal(machine(s, id).output[item], count, item);
    if (stop && Object.keys(machine(s, id).input).length) {
      await press('P');
      await press('U');
      assert.deepEqual(machine(await press('P'), id).input, {});
    }
    const picked = await takeOutput(game, id);
    assert.equal(picked.field.items[item], before + count, picked.field.message);
    console.log('Collected', count, item, picked.frame);
  }

  async function retrofit(id) {
    const before = await face(game, id);
    await press('B');
    const preview = await press('8');
    assert.match(preview.field.workshop.instructions, /Retrofit hearth/);
    const built = await press('E');
    const m = machine(built, id);
    assert.equal(m.kind, 'Firebrick furnace', built.field.message);
    assert.deepEqual(m.pose, machine(before, id).pose);
    assert.equal(built.field.items.Bronze ?? 0, before.field.items.Bronze - 4);
    assert.equal(built.field.items.Firebrick ?? 0, before.field.items.Firebrick - 27);
  }

  // Temporarily reclaim the south bench bay for the second clay hearth.
  // Rebuild this bench for pipe and cable once the steel run is complete.
  const mechanical = workshop.stations.find(m => m.kind === 'Mechanical bench');
  assert.ok(mechanical, 'Expected the bench used for the first steam fittings');
  await face(game, mechanical.id);
  const reclaimed = await press('K');
  assert.equal(reclaimed.field.items.Plank, (items.Plank ?? 0) + 4);

  // Begin both clay loads first. Coal is used before any reserved wood.
  const second = await hearth(-2, 4);
  const iron = await hearth(2, 4);
  const tin = await hearth(-2, -4);
  const copper = await hearth(2, -4);
  const charcoal = await hearth(0, -4);
  await startJob(kiln, 'Fire clay');
  await startJob(second, 'Fire clay');
  await startJob(iron, 'Smelt iron');
  await startJob(copper, 'Smelt copper ore');
  await startJob(tin, 'Smelt tin');
  await startJob(charcoal, 'Char wood');
  await game.capture();
  await checkpoint(game, 'kilns');

  // Reserve the first twelve heats. Iron and charcoal keep processing.
  await collect(iron, 'Iron', 12, false);
  await collect(charcoal, 'Charcoal', 12, false);
  await collect(tin, 'Tin', 17);
  await collect(copper, 'Copper', 21, false);
  await face(game, bench);
  await craft(game, 'Bronze blend', 7, 4);
  await startJob(tin, 'Cast bronze');

  await collect(second, 'Firebrick', 27);
  await retrofit(second);
  await startJob(second, 'Forge steel');
  await game.capture();
  await checkpoint(game, 'first-furnace');

  // Return the auxiliary hearth, keep one reusable hearth, and bank the
  // copper, tin and bronze needed for wire, pipe and the electrical machines.
  await collect(charcoal, 'Charcoal', 20);
  await press('K');
  await collect(iron, 'Iron', 24);
  const first = await face(game, second);
  assert.equal(machine(first, second).output.Steel, 1);
  assert.match(first.field.workshop.instructions, /Rated +2 \/ min/);
  await game.capture();
  await checkpoint(game, 'first-steel');
  await collect(copper, 'Copper', 28);
  await press('K');
  await collect(tin, 'Bronze', 28);
  await collect(kiln, 'Firebrick', 54);
  await retrofit(kiln);
  await retrofit(iron);

  // The first two loadable rows after Fill are charcoal and iron. Split
  // both stacks evenly. A small surplus of iron is reclaimed at the end.
  await face(game, kiln);
  await press('I');
  await press('2');
  for (let i = 0; i < 2; i++) {
    await press('Down');
    await press('Right');
    await press('Enter');
  }
  await press('Escape');
  await startJob(iron, 'Forge steel');
  const busy = await checkpoint(game, 'furnaces');
  for (const id of [kiln, iron]) {
    assert.deepEqual(machine(busy, id).input, { Charcoal: 10, Iron: 12 });
    assert.ok(machine(busy, id).running);
  }
  assert.ok(machine(busy, second).produced >= 1);
  await game.capture();
  await collect(second, 'Steel', 12);
  await collect(kiln, 'Steel', 10);
  await collect(iron, 'Steel', 10);
  const ready = await checkpoint(game, 'steel');
  assert.equal(ready.field.items.Steel, 32);
  assert.equal(ready.field.items.Iron, 4);
  assert.ok(ready.field.items.Copper >= 28 && ready.field.items.Tin >= 10);
  assert.ok(ready.field.items.Bronze >= 21);
  await game.capture();
}
