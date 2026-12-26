// Duplicate an installed hearth with the field controls and a single stone batch.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { step, capture, cwd, sha256 } = game;
  const { aim, press, take } = controls(game);
  const shop = s => s.field.workshop;
  const evidence = { sha256 };
  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; s.saves.busy && i < 90; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, JSON.stringify(s.saves));
    return s;
  }

  const start = await step(30);
  assert.ok(start.hidden && !start.pack && !start.paused);
  assert.deepEqual(start.field.items, {});
  if (start.smooth) await press('F4');
  await aim(-1.16, 0.18, -4.6);
  await take('Stone', 32);
  await aim(-4, 0, 2);
  await press('B');
  await press('2');
  await press('F');
  const built = await press('E');
  assert.equal(shop(built).building, null);
  const [hearth] = shop(built).stations;
  assert.equal(hearth.kind, 'Hearth');
  assert.equal(shop(await aim(-4, 0.7, 2)).target, hearth.id);
  await press('Next');
  const source = shop(await press('P')).stations[0];
  assert.ok(source.paused);
  assert.equal(source.job, 'Smelt tin');
  assert.equal(source.pose[1], 1);

  const copy = shop(await press('T'));
  assert.equal(copy.copy, source.id);
  assert.equal(copy.previewJob, source.job);
  assert.equal(copy.turns, 1);
  await aim(0, 0, 0);
  const blocked = await press('E');
  assert.equal(blocked.field.items.Stone, 24);
  assert.deepEqual(shop(blocked).stations, [source]);
  assert.equal(shop(blocked).copy, source.id);

  const preview = await aim(4, 0, 2);
  assert.match(shop(preview).instructions, /Smelt tin/);
  assert.match(shop(preview).instructions, /Ready to place/);
  evidence.preview = preview;
  await capture();
  await step(4, ['Shift', 'E']);
  const repeat = await step(2);
  assert.equal(shop(repeat).copy, source.id);
  assert.equal(repeat.field.items.Stone, 16);
  assert.equal(shop(repeat).stations.length, 2);

  await aim(4, 0, 0);
  await press('F');
  const done = await press('E');
  assert.equal(shop(done).building, null);
  assert.equal(done.field.items.Stone, 8);
  const stations = shop(done).stations;
  assert.deepEqual(stations[0], source);
  assert.equal(new Set(stations.map(s => s.id)).size, 3);
  assert.deepEqual(stations.map(s => s.pose[1]), [1, 1, 2]);
  for (const machine of stations.slice(1)) {
    assert.equal(machine.job, source.job);
    assert.ok(!machine.paused && machine.progress === 0);
    assert.deepEqual(machine.input, {});
    assert.deepEqual(machine.output, {});
  }
  evidence.installed = done;
  await capture();
  const saved = await checkpoint('F6');
  assert.equal(saved.saves.saved, 1);
  await aim(4, 0.7, 0);
  assert.equal((await press('Q')).field.items.Stone, 16);
  await aim(-4, 0.7, 2);
  assert.equal(shop(await press('T')).copy, source.id);
  const restored = await checkpoint('F9');
  assert.equal(restored.saves.restores, 1);
  assert.equal(shop(restored).copy, null);
  assert.equal(shop(restored).building, null);
  assert.deepEqual(shop(restored).stations, stations);
  assert.deepEqual(restored.field.items, done.field.items);
  evidence.restored = restored;
  writeFileSync(join(cwd, 'copy.json'), JSON.stringify(evidence, null, 2));
  console.log('Copy controls passed', { frames: restored.frame, stone: restored.field.items.Stone });
}, { layout: 0 });
