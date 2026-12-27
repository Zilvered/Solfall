// Continue the terrace workshop through the four mechanical-only studies.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, face, feed, machine } from './kit.mjs';

export async function studies(game) {
  const { press } = controls(game);
  const { state, step } = game;
  const sample = 'Mechanical sample';
  const { stations } = (await state()).field.workshop;
  function id(kind) {
    const station = stations.find(m => m.kind === kind);
    assert.ok(station, 'Missing ' + kind);
    return station.id;
  }
  const lab = id('Research bench');
  const hearth = id('Hearth');
  const crusher = id('Steam crusher');

  async function collect(station, item, count) {
    let s = await face(game, station);
    const before = s.field.items[item] ?? 0;
    // A smelt takes one five-second step, grinding takes two. Check every
    // step so the auto-fed hearth stops at the requested ingot count.
    for (let i = 0; i < 2 * count && (machine(s, station).output[item] ?? 0) < count; i++) {
      assert.ok(machine(s, station).running, machine(s, station).status);
      s = await step(300);
    }
    assert.equal(machine(s, station).output[item], count, machine(s, station).status);
    await press('U');
    s = await press('Z');
    assert.equal(s.field.items[item], before + count, s.field.message);
  }
  async function craft(item, batches, yieldPerBatch) {
    let s = await face(game, id('Workbench'));
    const before = s.field.items[item] ?? 0;
    const product = yieldPerBatch + ' ' + item;
    for (let i = 0; i < 21 && !s.field.workshop.instructions.includes(product); i++) {
      s = await press('Next');
    }
    assert.ok(s.field.workshop.instructions.includes(product), s.field.workshop.instructions);
    for (let i = 0; i < batches; i++) s = await press('C');
    assert.equal(s.field.items[item], before + batches * yieldPerBatch, s.field.message);
  }
  async function complete(name, seconds, produced, remaining) {
    let s = await state();
    assert.ok(machine(s, lab).status.includes(name), s.field.message || machine(s, lab).status);
    for (let elapsed = 0; elapsed < seconds && machine(s, lab).produced < produced; elapsed += 5) {
      assert.ok(machine(s, lab).running, machine(s, lab).status);
      s = await step(300);
    }
    assert.equal(machine(s, lab).produced, produced);
    assert.equal(machine(s, lab).input[sample] ?? 0, remaining);
  }

  const initial = await face(game, lab);
  if (!machine(initial, lab).produced) await complete('Basic Mechanics', 15, 1, 2);
  const basic = await checkpoint(game, 'mechanics');
  assert.equal(machine(basic, lab).produced, 1);
  assert.equal(machine(basic, lab).input[sample], 2);

  // Two copper ingots from the trial plus four more and two tin yield eight bronze.
  await feed(game, hearth, 'Smelt copper ore');
  await collect(hearth, 'Copper', 4);
  await feed(game, hearth, 'Smelt tin');
  await collect(hearth, 'Tin', 2);
  await craft('Paper', 2, 2);
  await craft('Bronze blend', 2, 4);
  await feed(game, crusher, 'Grind coal');
  await feed(game, hearth, 'Cast bronze');
  await collect(crusher, 'Coal dust', 4);
  await collect(hearth, 'Bronze', 8);
  await craft(sample, 4, 4);
  await face(game, lab);
  const loaded = await press('C');
  assert.equal(machine(loaded, lab).input[sample], 18);
  assert.equal(loaded.field.items.Bronze, 7);
  assert.equal(loaded.field.items.Stone, basic.field.items.Stone);

  // Steel first. The two sibling studies are independent prerequisites for power.
  await press('Next');
  await press('Next');
  await press('Enter');
  await complete('Primitive Metallurgy', 45, 2, 12);
  await checkpoint(game, 'metallurgy');
  await press('Prev');
  await press('Enter');
  await complete('Metalworking', 30, 3, 8);
  await press('Next');
  await press('Next');
  await press('Enter');
  for (let i = 0; i < 6; i++) await step(300);
  assert.equal((await press('I')).console.id, lab);
  const halfway = await press('4');
  assert.equal(halfway.console.tab, 'Research');
  assert.ok(Math.abs(machine(halfway, lab).progress - 0.5) < 0.01);
  assert.equal(machine(halfway, lab).input[sample], 8);
  await game.capture();
  await press('Escape');
  await complete('Electrical Theory', 30, 4, 0);
  assert.match((await press('Enter')).field.message, /Already researched/);
  await checkpoint(game, 'electrical');
}
