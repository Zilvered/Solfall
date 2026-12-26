// No inventory injection or teleport. Use the player's reset key to retrace trips.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { withGame } from './session.mjs';

await withGame(async ({ step, state, capture, cwd, sha256 }) => {
  const checkpoints = { sha256 };
  const look = async (x, y, z) => {
    const s = await state();
    const [px, py, pz] = s.feet;
    const yaw = Math.atan2(px-x, pz-z) * 180 / Math.PI;
    const pitch = Math.atan2(y-py-1.65, Math.hypot(x-px, z-pz)) * 180 / Math.PI;
    const dx = ((s.yaw-yaw+540)%360-180)/0.12;
    return step(2, [], [dx/2, (s.pitch-pitch)/0.24]);
  };
  const press = async key => {
    const s = await step(1, [key]);
    await step(3);
    return s;
  };
  const take = async (item, count, point, key = 'E') => {
    await look(...point);
    const s = await press(key);
    assert.equal(s.field.items[item], count, JSON.stringify(s));
    checkpoints[item] = s;
    return s;
  };

  const start = await step(30);
  assert.ok(start.hidden && !start.pack);
  assert.deepEqual(start.field.items, {});
  const raw = await press('F4');
  assert.equal(raw.smooth, false);
  await press('Tab');
  const short = await press('1');
  assert.match(short.field.message, /Need/);
  assert.deepEqual(short.field.items, {});
  await press('Escape');

  const aim = await look(1.72, 0.16, -3.3);
  assert.equal(aim.field.message, '', 'Closing the pack clears stale recipe feedback');
  await capture();
  await press('Tab');
  await step(2, ['E']);
  await step(1, ['E','Escape']);
  const held = await step(24, ['E']);
  assert.deepEqual(held.field.items, {}, 'A held inventory key cannot start harvesting on exit');
  await step(3);
  await take('Wood', 4, [1.72, 0.16, -3.3]);
  await take('Stone', 4, [-1.16, 0.18, -4.6]);
  await take('Berries', 4, [-3.89, 0.46, -3.2]);
  await press('R');
  await step(28, ['W']);
  await take('Fiber', 4, [3.12, 0.42, -6.9]);
  const open = await press('Tab');
  assert.ok(open.pack && !open.paused);
  const cursor = await step(4, ['W'], [80, 30]);
  assert.deepEqual(cursor.feet, open.feet);
  assert.equal(cursor.pitch, open.pitch);
  assert.equal(cursor.yaw, open.yaw);
  await step(2);
  const tool = await press('1');
  assert.deepEqual(tool.field.items, { Wood: 2, Stone: 1, Fiber: 3, Berries: 4, 'Stone pick': 1 });
  await capture();
  checkpoints.tool = tool;
  const closed = await press('Escape');
  assert.ok(!closed.pack && !closed.paused);
  await press('R');
  await step(60, ['Shift','A']);
  await step(75, ['Shift','W']);
  const ore = await take('Copper ore', 64, [-8, 0.8, -14], 'G');
  assert.equal(ore.field.wear, 64);
  assert.ok(ore.field.food < start.field.food);
  await capture();
  const snack = await press('C');
  assert.ok(snack.field.food > ore.field.food && snack.field.items.Berries === 3);
  const paused = await press('Escape');
  const waiting = await step(30, ['G']);
  assert.deepEqual(paused.field, waiting.field, 'The factory and field must pause together');
  checkpoints.end = waiting;
  writeFileSync(join(cwd,'gather.json'), JSON.stringify(checkpoints, null, 2));
  console.log('Opening checks passed', { frames: waiting.frame, goods: snack.field.items, wear: snack.field.wear });
}, { layout: 0 });
