import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { withGame } from './session.mjs';

const layout = Number(process.argv[2] ?? 0);
await withGame(async ({ cwd, step, capture, sha256 }) => {
  const start = await step(30);
  assert.deepEqual(start.feet, [0, 0, 0]);
  assert.deepEqual(start.copper, [[-8, -14], [6, -16], [-4, -18]][layout]);
  assert.ok(start.hidden && start.grounded);
  await capture();

  const mill = await step(180, ['A', 'Shift']);
  assert.ok(Math.abs(mill.feet[0] + 24) < 0.01 && mill.grounded, JSON.stringify(mill));
  const peak = await step(17, ['Space']);
  assert.ok(Math.abs(peak.feet[1] - 1) < 0.001);
  const home = await step(2, ['R']);
  assert.deepEqual(home.feet, start.feet);

  const shore = await step(90, ['S', 'Shift']);
  const ford = await step(205, ['D', 'Shift']);
  assert.ok(ford.feet[1] < -0.45 && ford.grounded, JSON.stringify(ford));
  await capture();
  const bank = await step(352, ['D', 'Shift']);
  assert.ok(bank.feet[0] > 72 && Math.abs(bank.feet[1]-1) < 0.002 && bank.grounded, JSON.stringify(bank));
  assert.ok((await step(1, ['Escape'])).paused);
  await capture();
  writeFileSync(join(cwd, 'valley.json'), JSON.stringify(
    { layout, sha256, start, mill, peak, shore, ford, bank }, null, 2));
  console.log('Valley traversal passed', { layout, shore: shore.feet, ford: ford.feet, bank: bank.feet });
}, { layout });
