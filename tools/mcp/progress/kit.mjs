// The driver never decodes or edits a save. The game writes each checkpoint with F6.
import assert from 'node:assert/strict';
import { constants, copyFileSync, mkdirSync, statSync, writeFileSync } from 'node:fs';
import { basename, extname, join } from 'node:path';
import { controls } from '../field-kit.mjs';
import { withGame } from '../session.mjs';

const slot = game => join(game.cwd, 'saves', 'manual-1.sav');

export function machine(s, id) {
  const station = s.field.workshop.stations.find(m => m.id === id);
  assert.ok(station, 'Missing station ' + id);
  return station;
}

export async function face(game, id) {
  const [x, y, z] = machine(await game.state(), id).pose[0];
  const s = await controls(game).aim(x, y + 0.7, z);
  assert.equal(s.field.workshop.target, id, 'Cannot reach station ' + id + ' from ' + s.feet);
  return s;
}

export async function feed(game, id, job) {
  const { press } = controls(game);
  let s = await face(game, id);
  for (let i = 0; i < 8 && machine(s, id).job !== job; i++) s = await press('Next');
  assert.equal(machine(s, id).job, job);
  return press('C');
}

export async function craft(game, item, batches = 1, yieldPerBatch = 1) {
  const { press } = controls(game);
  let s = await game.state();
  const before = s.field.items[item] ?? 0;
  // Only match the output in the header. The bill may also name this item.
  const selected = () => s.field.workshop.instructions.split('·')[0].trim()
    .endsWith(yieldPerBatch + ' ' + item);
  for (let i = 0; i < 21 && !selected(); i++) s = await press('Next');
  assert.ok(selected(), 'Cannot select ' + item);
  for (let i = 0; i < batches; i++) s = await press('C');
  assert.equal(s.field.items[item], before + batches * yieldPerBatch, item + ' · ' + s.field.message);
}

export async function place(game, kind, x, z, ...keys) {
  const { aim, press } = controls(game);
  await aim(x, 0, z);
  let s = await press('B');
  for (const key of keys) s = await press(key);
  assert.equal(s.field.workshop.building, kind);
  assert.match(s.field.workshop.instructions, /Ready to place/);
  const built = await press('C');
  assert.equal(built.field.workshop.stations.length, s.field.workshop.stations.length + 1, built.field.message);
  const m = built.field.workshop.stations.at(-1);
  assert.equal(m.kind, kind, built.field.message);
  // The seam bays sit on uneven terrain. The grid fixes only X and Z.
  const [east, height, south] = m.pose[0];
  assert.deepEqual([east, south], [x, z]);
  if (Math.abs(x) <= 6 && Math.abs(z) <= 4) assert.equal(height, 0);
  return m.id;
}

export async function connect(game, from, to, kind, approach) {
  const { press } = controls(game);
  const before = await face(game, from);
  assert.equal((await press('X')).field.workshop.source, from);
  if (approach) await approach();
  await face(game, to);
  const s = await press('C');
  assert.equal(s.field.workshop.links, before.field.workshop.links + 1, s.field.message);
  const route = s.field.workshop.routes.find(r => r.from === from && r.to === to && r.kind === kind);
  assert.ok(route, s.field.message);
  return route;
}

// Wait in five-second increments. Each job takes a multiple of five seconds.
// Return excess inputs before collecting, including idle hearth fuel.
export async function collect(game, id, item, count) {
  const { press } = controls(game);
  let s = await face(game, id);
  const before = s.field.items[item] ?? 0;
  const limit = s.frame + count * 1800 + 300;
  while ((machine(s, id).output[item] ?? 0) < count) {
    const m = machine(s, id);
    assert.ok(m.running && s.frame < limit, item + ' · ' + m.status);
    s = await game.step(300);
  }
  assert.equal(machine(s, id).output[item], count, item);
  if (Object.keys(machine(s, id).input).length) await press('U');
  s = await press('Z');
  assert.equal(s.field.items[item], before + count, s.field.message);
  console.log('Collected', item, count, s.frame);
  return s;
}

async function idle(game, s) {
  for (let i = 0; i < 120 && s.saves.busy; i++) s = await game.step(1);
  assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
  assert.equal(s.saves.slot, 1);
  assert.equal(s.saves.layout, 0);
  return s;
}

export async function checkpoint(game, label) {
  assert.match(label, /^[a-z0-9-]+$/);
  const before = await idle(game, await game.state());
  const saved = await idle(game, await game.step(1, ['F6']));
  assert.equal(saved.saves.saved, before.saves.saved + 1, saved.field.message);
  assert.match(saved.field.message, /Saved Slot 1/i);
  assert.ok(statSync(slot(game)).size > 0);
  const path = join(game.cwd, label + '.sav');
  copyFileSync(slot(game), path, constants.COPYFILE_EXCL);
  console.log('Checkpoint', saved.frame, path);
  return game.step(2);
}

export async function run(scenario, source) {
  if (source !== undefined) {
    assert.equal(extname(source), '.sav', 'Expected a gameplay checkpoint');
    assert.ok(statSync(source).isFile());
  }
  await withGame(async game => {
    const start = await game.state();
    assert.ok(start.hidden && start.low && !start.paused && !start.pack);
    assert.equal(start.saves.slot, 1);
    assert.equal(start.saves.layout, 0);
    if (source) {
      const fresh = await game.step(30);
      assert.ok(fresh.hidden && !fresh.paused && !fresh.pack);
      assert.equal(fresh.field.workshop.stations.length, 0);
      assert.deepEqual(fresh.field.items, {});
      mkdirSync(join(game.cwd, 'saves'), { recursive: true });
      copyFileSync(source, slot(game), constants.COPYFILE_EXCL);
      const restored = await idle(game, await game.step(1, ['F9']));
      assert.equal(restored.saves.restores, 1, restored.field.message);
      assert.match(restored.field.message, /Loaded Slot 1/i);
      await game.step(2);
      if (restored.smooth) assert.equal((await controls(game).press('F4')).smooth, false);
    }
    await scenario(game);
    const end = await idle(game, await game.state());
    writeFileSync(join(game.cwd, 'progress.json'), JSON.stringify({
      sha256: game.sha256, scenario: scenario.name, source: source && basename(source), end,
    }, null, 2));
    console.log('Passed', scenario.name, end.frame, 'frames');
  }, { layout: 0 });
}
