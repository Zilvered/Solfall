// Six hearths share the work. Two fire clay while the others supply bronze,
// iron and charcoal. Retrofit the first hearth while the others stay hot.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, face, feed, machine } from './kit.mjs';

export async function steel(game) {
  const { press, aim } = controls(game);
  const start = await press('R');
  const { items, workshop } = start.field;
  assert.ok(items.Stone >= 40 && items.Clay >= 96 && items.Wood >= 64);
  assert.ok(items['Iron ore'] >= 36 && items['Copper ore'] >= 21 && items['Tin ore'] >= 17);
  assert.ok(items.Bronze >= 4 && items.Coal >= 48);
  const bench = workshop.stations.find(m => m.kind === 'Workbench').id;
  const kiln = workshop.stations.find(m => m.kind === 'Hearth').id;

  async function hearth(x, z) {
    await aim(x, 0, z);
    await press('B');
    const plan = await press('2');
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
    const cycle = 300; // Five seconds per hearth batch at 60 frames per second.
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
    const picked = await press('Z');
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
  await press('F');
  await press('PageDown');
  await press('Down'); // Blend bronze
  for (let i = 1; i < 7; ++i) await press('Plus');
  assert.equal((await press('Enter')).field.items['Bronze blend'], 28);
  await press('Escape');
  await startJob(tin, 'Cast bronze');

  await collect(second, 'Firebrick', 27);
  await retrofit(second);
  await startJob(second, 'Forge steel');
  await game.capture();
  await checkpoint(game, 'first-furnace');

  // Reclaim the charcoal hearth and collect the next iron stock while the
  // 30-second steel cycle runs. Leave the first ingot in the furnace.
  await collect(charcoal, 'Charcoal', 20);
  await press('Q');
  await collect(iron, 'Iron', 24);
  const first = await face(game, second);
  assert.equal(machine(first, second).output.Steel, 1);
  assert.match(first.field.workshop.instructions, /Rated +2 \/ min/);
  await game.capture();
  await checkpoint(game, 'first-steel');
}
