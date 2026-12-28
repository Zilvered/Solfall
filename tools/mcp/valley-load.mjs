// Replay the playable export from two_hours_of_powered_production.
// All 50 lines have equal input. No restocking or simulation edits here.
import assert from 'node:assert/strict';
import { checkpoint as restore } from './progress/industrial.mjs';
import { checkpoint, run } from './progress/kit.mjs';

const [save, mode, ...extra] = process.argv.slice(2);
assert.ok(save && (!mode || mode === '--full') && !extra.length,
  'node tools/mcp/valley-load.mjs <export.sav> [--full]');

function verify(s, count) {
  const { stations, routes } = s.field.workshop;
  assert.equal(stations.length, 251);
  assert.equal(routes.length, 200);
  for (const kind of ['Water pipe', 'Steam pipe', 'LV cable', 'Belt']) {
    const links = routes.filter(r => r.kind === kind);
    assert.equal(links.length, 50, kind);
    assert.ok(links.every(r => r.transfers > 0), kind);
  }
  const furnaces = stations.filter(m => m.kind === 'LV electric furnace');
  const stores = stations.filter(m => m.kind === 'Industrial storage');
  assert.equal(furnaces.length, 50);
  assert.equal(stores.length, 50);
  for (const m of furnaces) {
    assert.equal(m.job, 'Forge steel');
    if (count < 60) assert.ok(m.running, m.id + ' ' + m.status);
    assert.equal(m.produced, count, 'Furnace ' + m.id);
  }
  for (const m of stores) assert.equal(m.output.Steel, count, 'Storage ' + m.id);
  assert.deepEqual(s.field.items, {});
}

await run(async function valleyLoad(game) {
  const start = await game.step(30);
  assert.equal(start.field.workshop.links, 200);
  await game.capture();
  // A cycle is 15 seconds. Allow another 3 seconds for belt delivery.
  let s = start;
  for (const count of mode === '--full' ? [1, 20, 40, 60] : [1]) {
    const until = 20 * (120 + 15 * count + 3);
    while (s.field.ticks < until) {
      const before = s.field.ticks;
      s = await game.step(Math.min(300, 3 * (until - before)));
      assert.ok(s.field.ticks > before, 'Production stopped');
    }
    verify(s, count);
    console.log('Delivered', count * 50, 'steel at tick', s.field.ticks);
    if (count !== 1) continue;
    await checkpoint(game, 'fifty-running');
    s = await restore(game, 'F9');
    assert.equal(s.saves.restores, 2);
    verify(s, count);
  }
  await game.capture();
}, save);
