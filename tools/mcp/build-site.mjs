// Replay an empty valley through the player's controls and the private test slot.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { withGame } from './session.mjs';

await withGame(async ({ step, state, capture, cwd, sha256 }) => {
  const evidence = { sha256, layout: 0 };
  const describe = s => JSON.stringify({
    feet: s.feet, site: s.site, items: s.field.items, message: s.field.message,
  });
  async function press(key) {
    await step(1, [key]);
    return step(2);
  }
  async function aim(x, y, z) {
    const s = await state();
    const [a, b, c] = s.feet;
    const yaw = Math.atan2(a - x, c - z) * 180 / Math.PI;
    const pitch = Math.atan2(y - b - 1.65, Math.hypot(x - a, z - c)) * 180 / Math.PI;
    // The raw camera consumes 0.12 degrees per pixel on each frame.
    return step(2, [], [((s.yaw - yaw + 540) % 360 - 180) / 0.24, (s.pitch - pitch) / 0.24]);
  }
  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; s.saves.busy && i < 90; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, JSON.stringify(s.saves));
    return s;
  }
  function site(s, count, open = 0) {
    assert.equal(s.site.count, count, describe(s));
    assert.equal(s.site.open, open, describe(s));
    return s;
  }

  const start = await step(30);
  assert.ok(start.hidden && !start.paused && !start.pack);
  assert.deepEqual(start.field.items, {});
  site(start, 0);
  if (start.smooth) assert.equal((await press('F4')).smooth, false);

  // Saw eight planks at a workbench. Recover the bench to clear the west aisle.
  await aim(1.72, 0.16, -3.3);
  assert.equal((await press('G')).field.items.Wood, 12);
  await aim(-1.16, 0.18, -4.6);
  assert.equal((await press('G')).field.items.Stone, 32);
  await aim(-4, 0, 0);
  await press('B');
  await press('1');
  const bench = await press('E');
  assert.equal(bench.field.workshop.stations[0]?.kind, 'Workbench', describe(bench));
  await aim(-4, 0.7, 0);
  for (const n of [4, 8]) assert.equal((await press('C')).field.items.Plank, n);
  const stock = await press('K');
  assert.equal(stock.field.workshop.stations.length, 0);
  assert.deepEqual(stock.field.items, { Wood: 10, Stone: 32, Plank: 8 });
  evidence.stock = stock;

  // Sprint west, then aim at the middle of the bay four metres north.
  await press('R');
  const pad = await step(90, ['Shift', 'A']);
  assert.ok(Math.abs(pad.feet[0] + 12) < 0.2, describe(pad));
  await aim(-12, 0, -4);
  await press('H');
  const unsupported = await press('5');
  assert.match(unsupported.site.instructions, /supported bay/i, describe(unsupported));
  assert.deepEqual(site(await press('E'), 0).field.items, stock.field.items);

  const quote = await press('1');
  assert.match(quote.site.instructions, /2 Plank.*2 Stone/, describe(quote));
  const slab = site(await press('E'), 1);
  assert.deepEqual(slab.field.items, { Wood: 10, Stone: 30, Plank: 6 });
  const door = await press('5');
  assert.match(door.site.instructions, /3 Plank/, describe(door));
  await capture();
  const built = site(await press('E'), 2);
  assert.deepEqual(built.field.items, { Wood: 10, Stone: 30, Plank: 3 });
  const blocked = site(await press('Q'), 2);
  assert.match(blocked.field.message, /support.*attached/i, describe(blocked));
  assert.deepEqual(blocked.field.items, built.field.items);
  evidence.support = blocked;

  // Save the open shutter, then close it and dismantle in dependency order.
  await press('H');
  const closed = await aim(-12, 1.65, -5);
  assert.match(closed.site.instructions, /Open door/i, describe(closed));
  await capture();
  site(await press('C'), 2, 1);
  const saved = site(await checkpoint('F6'), 2, 1);
  assert.equal(saved.saves.saved, 1, describe(saved));
  evidence.saved = saved;
  site(await press('E'), 2);
  await press('H');
  assert.deepEqual(site(await press('Q'), 1).field.items, slab.field.items);
  await aim(-12, 0, -4);
  const cleared = site(await press('Q'), 0);
  assert.deepEqual(cleared.field.items, stock.field.items);
  evidence.refund = cleared;
  await press('H');

  const loaded = site(await checkpoint('F9'), 2, 1);
  assert.equal(loaded.saves.restores, 1, describe(loaded));
  assert.deepEqual(loaded.field.items, saved.field.items);
  assert.deepEqual(loaded.feet, saved.feet);
  evidence.restored = loaded;
  await step(3);
  await capture();

  // The closed shutter must stop the player. The same path must clear once open.
  site(await press('E'), 2);
  const stopped = site(await step(50, ['W', 'Shift']), 2);
  assert.ok(stopped.feet[2] > -4.7 && stopped.feet[2] < -4.5, describe(stopped));
  site(await press('C'), 2, 1);
  const through = site(await step(18, ['W', 'Shift']), 2, 1);
  assert.ok(through.feet[2] < -6 && through.grounded, describe(through));
  evidence.stopped = stopped;
  evidence.through = through;

  writeFileSync(join(cwd, 'build-site.json'), JSON.stringify(evidence, null, 2));
  console.log('Construction checks passed', { frames: through.frame, site: through.site, saves: through.saves });
}, { layout: 0 });
