import assert from 'node:assert/strict';
import { statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { withGame } from './mcp/session.mjs';

await withGame(async ({ cwd, step, state, capture, sha256 }) => {
  const start = await step(20);
  assert.equal(start.hidden, true);
  assert.equal(start.low, !process.argv.includes('--default-graphics'));
  assert.equal(start.samples, start.low ? 1 : 4);
  assert.equal(start.frame, 20);
  assert.ok(start.grounded && !start.paused);
  assert.deepEqual(await state(), start, 'Waiting for MCP must not advance the simulation');

  const peak = await step(17, ['Space']);
  assert.ok(Math.abs(peak.feet[1] - 1) < 0.001, 'One metre jump');
  assert.ok((await step(30)).grounded);

  // Cross the finish rather than stopping exactly on the floating point boundary at frame 105.
  const sprint = await step(115, ['Shift', 'W']);
  assert.ok(Math.abs(sprint.lane - 1.25) < 0.002, 'Sprint across ten metres: ' + JSON.stringify(sprint));
  assert.deepEqual((await step(1, ['R'])).feet, start.feet);
  await step(2);
  const turn = await step(60, ['F5']);
  assert.ok(Math.abs((turn.yaw - start.yaw + 360) % 360 - 45) < 0.01, 'Camera pan rate');
  const raw = await step(1, ['F4', 'F3'], [100, -50]);
  assert.ok(!raw.smooth && raw.debug);
  assert.ok(Math.abs(raw.pitch - 6) < 0.01);
  const paused = await step(1, ['Escape']);
  assert.ok(paused.paused);
  assert.deepEqual((await step(10, ['W', 'Space'])).feet, paused.feet);
  const image = await capture();
  assert.ok(statSync(image).size > 1000, 'Game-only screenshot');
  const resumed = await step(1, ['Escape', 'W', 'Space']);
  assert.ok(!resumed.paused && resumed.grounded);
  assert.deepEqual(resumed.feet, paused.feet, 'Held keys ignored on resume');
  const end = await step(2);
  const report = { sha256, start, peak, sprint, turn, raw, paused, end };
  writeFileSync(join(cwd, 'yard.json'), JSON.stringify(report, null, 2));
  console.log('Yard checks passed', { frames: end.frame, jump: peak.feet[1], lane: sprint.lane });
});
