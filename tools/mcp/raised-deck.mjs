// Reproduce the north stair that once invalidated a hearth's deck support on load.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { withGame } from './session.mjs';

await withGame(async ({ step, state, capture, cwd, sha256 }) => {
  const detail = s => JSON.stringify({ feet: s.feet, site: s.site, field: s.field });
  async function press(...keys) {
    await step(1, keys);
    return step(3);
  }
  async function aim(x, y, z) {
    const s = await state();
    const [a, b, c] = s.feet;
    const yaw = Math.atan2(a - x, c - z) * 180 / Math.PI;
    const pitch = Math.atan2(y - b - 1.65, Math.hypot(x - a, z - c)) * 180 / Math.PI;
    return step(2, [], [((s.yaw - yaw + 540) % 360 - 180) / 0.24, (s.pitch - pitch) / 0.24]);
  }
  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; s.saves.busy && i < 90; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, detail(s));
    return s;
  }
  const start = await step(30);
  assert.ok(start.hidden && !start.paused && !start.pack && start.site.count === 0);
  assert.deepEqual(start.field.items, {});
  if (start.smooth) assert.equal((await press('F4')).smooth, false);
  await aim(1.72, 0.16, -3.3);
  assert.equal((await press('G')).field.items.Wood, 12);
  await aim(-1.16, 0.18, -4.6);
  assert.equal((await press('G')).field.items.Stone, 32);
  await aim(-4, 0, 0);
  await press('B', '1');
  assert.equal((await press('E')).field.workshop.stations[0]?.kind, 'Workbench');
  await aim(-4, 0.7, 0);
  assert.equal((await press('C')).field.items.Plank, 4);
  const stock = await press('K');
  assert.deepEqual(stock.field.items, { Wood: 11, Stone: 32, Plank: 4 });
  assert.equal(stock.field.workshop.stations.length, 0);

  // Approach from the north. The slab top and its north edge are both visible.
  await press('R');
  await step(120, ['Shift', 'A']);
  await step(30, ['Shift', 'W']);
  await aim(-16, 0, 0);
  await press('H', 'PageUp');
  const slab = await press('E');
  assert.equal(slab.site.count, 1, detail(slab));
  await press('H');
  await aim(-16, 1, 0);
  const quote = await press('B', '2');
  assert.match(quote.field.workshop.instructions, /Ready to place/i, detail(quote));
  const placed = await press('E');
  const hearth = placed.field.workshop.stations[0];
  assert.equal(hearth?.kind, 'Hearth', detail(placed));
  assert.deepEqual(hearth.pose[0], [-16, 1, 0]);

  // A stair climbs north from y=1. Its first tread borders the z=-0.82 probe.
  await aim(-16, 0.90, -1);
  const stair = await press('H', '8');
  assert.match(stair.site.instructions, /2 Plank/, detail(stair));
  const built = await press('E');
  assert.equal(built.site.count, 2, detail(built));
  assert.deepEqual(built.field.items, { Wood: 11, Stone: 22 });
  await press('H');
  const saved = await checkpoint('F6');
  assert.equal(saved.saves.saved, 1, detail(saved));

  // Dismantle the visible stair and hearth so loading has to reconstruct both.
  await aim(-16, 1.65, -2);
  await press('H');
  assert.equal((await press('Q')).site.count, 1);
  await press('H');
  await aim(-16, 1.65, 0);
  assert.equal((await press('K')).field.workshop.stations.length, 0);
  const restored = await checkpoint('F9');
  assert.equal(restored.saves.restores, 1, detail(restored));
  assert.equal(restored.site.count, 2);
  assert.deepEqual(restored.field.workshop.stations, [hearth]);
  assert.deepEqual(restored.field.items, saved.field.items);

  // Select the exposed east edge without hitting the hearth or stair.
  await press('R');
  await step(90, ['Shift', 'A']);
  await aim(-15, 0.90, 0);
  await capture();
  await press('H');
  const refused = await press('Q');
  assert.match(refused.field.message, /equipment.*deck/i, detail(refused));
  assert.equal(refused.site.count, 2);
  assert.deepEqual(refused.field.workshop.stations, [hearth]);
  assert.deepEqual(refused.field.items, saved.field.items);
  writeFileSync(join(cwd, 'raised-deck.json'), JSON.stringify({ sha256, saved, restored, refused }, null, 2));
  console.log('Raised deck checks passed', { frames: refused.frame, pose: hearth.pose, saves: refused.saves });
}, { layout: 0 });
