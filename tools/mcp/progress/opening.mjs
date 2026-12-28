// Start on the default terrace. Use two hearths in parallel, then turn the first
// doubled copper and coal dust into evidence for the research bench.
import assert from 'node:assert/strict';
import { controls, stockWorkshop } from '../field-kit.mjs';
import { checkpoint, face, feed, gatherStock, machine, steamParts, takeOutput } from './kit.mjs';

export async function opening(game) {
  const { press, aim } = controls(game);
  const { step, capture } = game;

  async function denied(reason) {
    await aim(0, 0, 4);
    await press('B');
    const preview = await press('5');
    assert.match(preview.field.workshop.instructions, reason);
    const attempt = await press('C');
    assert.match(attempt.field.message, reason);
    assert.deepEqual(attempt.field.workshop.stations, preview.field.workshop.stations);
    assert.deepEqual(attempt.field.items, preview.field.items);
    assert.ok(!(await press('Escape')).paused);
  }

  async function place(key, kind, x, z) {
    await aim(x, 0, z);
    await press('B');
    const preview = (await press(key)).field.workshop;
    assert.equal(preview.building, kind);
    assert.match(preview.instructions, /Ready to place/);
    const s = await press('C');
    const station = s.field.workshop.stations.find(m =>
      m.kind === kind && m.pose[0][0] === x && m.pose[0][2] === z);
    assert.ok(station, s.field.message);
    await face(game, station.id);
    return station.id;
  }

  // Stop between completions. U returns all surplus ingredients before collecting.
  async function collect(id, item, count, seconds = 5, warmup = 0) {
    let s = await face(game, id);
    const end = s.frame + (warmup + seconds * count + 2) * 60;
    while ((machine(s, id).output[item] ?? 0) < count) {
      const m = machine(s, id);
      assert.ok(s.frame < end && (m.running || /warming/i.test(m.status)), JSON.stringify(m));
      const missing = count - (m.output[item] ?? 0);
      const wait = m.running ? Math.ceil((missing - m.progress) * seconds * 60) : 300;
      s = await step(Math.max(3, Math.min(300, wait)));
    }
    assert.equal(machine(s, id).output[item], count);
    if (Object.keys(machine(s, id).input).length) await press('U');
    const collected = await takeOutput(game, id);
    assert.equal(collected.field.items[item], (s.field.items[item] ?? 0) + count);
    console.log('Collected', item, count, collected.frame);
  }

  async function craft(item, count, advance = true) {
    let s = await face(game, bench);
    if (advance) s = await press('Next');
    const made = await press('C');
    assert.equal(made.field.items[item], (s.field.items[item] ?? 0) + count, made.field.message);
  }

  await stockWorkshop(game, 0, gatherStock);
  await denied(/workbench first/i);
  const bench = await place('1', 'Workbench', -4, 0);
  await denied(/Need 2 more Bronze/i);
  await press('R');
  await step(23, ['S']);
  const branches = await aim(-4.18, 0.16, 4.4);
  assert.equal((await gatherStock(game, branches, 'Wood', 12)).field.items.Wood, 14);
  await press('R');
  const a = await place('2', 'Hearth', -4, 2);
  await feed(game, a, 'Smelt copper ore');
  const b = await place('2', 'Hearth', -4, -2);
  await feed(game, b, 'Smelt tin');
  await craft('Plank', 4, false);
  await craft('Paper', 2);
  await collect(b, 'Tin', 5);
  await feed(game, b, 'Smelt iron');
  await collect(b, 'Iron', 3);
  await craft('Water pail', 1);
  await feed(game, b, 'Char wood');
  await collect(b, 'Charcoal', 1);
  await collect(a, 'Copper', 15);

  // Split the casts, then collect river water while both hearths are active.
  for (let n = 0; n < 3; n++) await craft('Bronze blend', 4, n === 0);
  await feed(game, a, 'Cast bronze');
  for (let n = 0; n < 2; n++) await craft('Bronze blend', 4, false);
  await feed(game, b, 'Cast bronze');
  await press('R');
  await step(120, ['Shift', 'D']);
  await aim(19, -0.45, 0);
  assert.equal((await press('C')).field.items['Water (L)'], 4);
  await press('R');
  await collect(b, 'Bronze', 8);
  await press('K');
  await collect(a, 'Bronze', 12);
  await craft('Bronze pipe', 4);
  await steamParts(game, bench, 1);

  const boiler = await place('3', 'Boiler', 4, -2);
  await press('C');
  const crusher = await place('4', 'Steam crusher', 4, 2);
  await face(game, boiler);
  await press('X');
  await face(game, crusher);
  assert.equal((await press('C')).field.workshop.links, 1);
  const loaded = await feed(game, crusher, 'Crush copper');
  assert.match(machine(await step(6), crusher).status, /warming/i);
  await capture();
  await collect(crusher, 'Crushed copper', 2, 5, 120);
  const next = await feed(game, crusher, 'Grind coal');
  assert.equal(next.field.items['Copper ore'], machine(loaded, crusher).input['Copper ore'] - 1);
  await feed(game, a, 'Smelt crushed copper');
  await collect(a, 'Copper', 2);
  await collect(crusher, 'Coal dust', 1, 10);

  const lab = await place('5', 'Research bench', 0, 4);
  assert.match((await press('Enter')).field.message, /Mechanical sample/i);
  await craft('Mechanical sample', 4);
  await face(game, lab);
  await press('I');
  assert.equal((await press('4')).console.tab, 'Research');
  assert.equal(machine(await press('Enter'), lab).input['Mechanical sample'], 4);
  await press('Escape');
  await press('Enter');
  const active = await step(90);
  assert.match(machine(active, lab).status, /Basic Mechanics/);
  assert.ok(machine(active, lab).progress > 0);
  await press('I');
  assert.equal((await press('4')).console.tab, 'Research');
  await capture();
  assert.ok((await press('H')).console.hint > 0);
  await press('H');
  await press('Down'); // Explicitly select Cancel on the active first study.
  const refund = await press('Enter');
  assert.equal(refund.field.items['Mechanical sample'], 4);
  assert.equal(machine(refund, lab).progress, 0);
  await press('Escape');
  await press('C');
  await press('Enter');
  const retry = await step(30);
  const study = machine(retry, lab);
  assert.match(study.status, /Basic Mechanics/);
  assert.ok(study.running && study.progress > 0 && study.progress < 1);
  assert.equal(study.input['Mechanical sample'], 4);
  assert.equal(study.produced, 0);
  assert.ok(!retry.field.items['Mechanical sample']);
  await checkpoint(game, 'opening');
}
