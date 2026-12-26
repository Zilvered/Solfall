import assert from 'node:assert/strict';
import { withGame } from './session.mjs';

// Keep four sessions live together and check that each advances independently.
const directories = [];
let release;
const ready = new Promise(resolve => { release = resolve; });
const sessions = [1, 2, 3, 4].map(frames => withGame(async ({ cwd, step, state }) => {
  const before = await step(frames);
  assert.ok(before.hidden);
  assert.equal(before.frame, frames);
  directories.push(cwd);
  if (directories.length === 4) release();
  await ready;
  assert.deepEqual(await state(), before);
  assert.equal((await step(1)).frame, frames + 1);
}).finally(release)); // Unblock peers even if a client fails during startup.

// Let every session close its own processes before reporting any failure.
const results = await Promise.allSettled(sessions);
for (const result of results) {
  if (result.status === 'rejected') throw result.reason;
}
assert.equal(new Set(directories).size, 4);
console.log('Four hidden clients passed independent frame checks and exited cleanly.');
