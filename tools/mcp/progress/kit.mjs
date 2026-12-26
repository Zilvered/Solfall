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
  return press('E');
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
