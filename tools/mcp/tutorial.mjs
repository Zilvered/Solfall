// Only settings cross this process boundary. Each world starts empty.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { controls, starterBench } from './field-kit.mjs';
import { withGame } from './session.mjs';

const small = process.argv.includes('--small');
if (small) process.env.SOLFALL_MCP_SMALL = '1';
const [width, height] = process.env.SOLFALL_MCP_SMALL === '1' ? [800, 500] : [960, 540];
const pointer = [0.6 * (40 + 422) / width, 0.5 + 0.6 * (752 - 392) / height];
let settingsFrom;

async function toggle(game, enabled) {
  const { press } = controls(game);
  assert.ok((await press('Escape')).paused);
  await game.perform({ op: 'step', frames: 2, pointer, left: true });
  const s = await game.step(3);
  assert.equal(s.tutorial, enabled);
  await game.capture();
  const resumed = await press('Escape');
  assert.ok(!resumed.paused && resumed.field.hud.visible);
  assert.equal(resumed.field.hud.objectiveVisible, enabled);
  assert.equal(resumed.guide.following, null);
  return resumed;
}

await withGame(async game => {
  const { press } = controls(game);
  const start = await game.step(30);
  assert.ok(start.low && start.hidden && start.tutorial && start.field.hud.objectiveVisible);
  assert.ok(!start.guide.visible && !start.guide.tracked);
  await press('J');
  const steps = await press('T');
  assert.match(steps.guide.following, /wood/);
  assert.ok(!steps.guide.visible && !steps.guide.tracked && !steps.guide.route);
  await game.capture();
  const off = await toggle(game, false);
  assert.ok(!off.guide.visible && !off.field.hud.tipVisible);
  assert.deepEqual(off.field.items, {});
  await game.capture();
  await press('J');
  const disabled = await press('T');
  assert.ok(disabled.guide.open && !disabled.guide.following);
  await game.capture();
  const manual = await press('Enter');
  assert.ok(manual.guide.visible && manual.guide.tracked && !manual.field.hud.objectiveVisible);
  await game.capture();
  await press('J');
  await press('Backspace');
  assert.ok(!(await press('Escape')).guide.visible);
  settingsFrom = join(game.cwd, 'saves', 'settings.sav');
}, { layout: 0 });

await withGame(async game => {
  const { press, aim } = controls(game);
  const fresh = await game.step(30);
  assert.ok(!fresh.tutorial && !fresh.guide.visible && !fresh.field.hud.objectiveVisible);
  assert.deepEqual(fresh.field.items, {});
  if (fresh.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  assert.equal((await press('G')).field.items.Wood, 12);
  await game.capture();
  const on = await toggle(game, true);
  assert.equal(on.field.items.Wood, 12);
  await press('J');
  const resumed = await press('T');
  assert.match(resumed.guide.following, /B.*1.*Workbench.*E/);
  assert.ok(!resumed.guide.visible && !resumed.guide.route);
  await game.capture();
  await starterBench(game);
  const placed = await game.state();
  assert.match(placed.guide.following, /stone/i);
  assert.ok(!placed.guide.visible && !placed.guide.route);
  console.log('Tutorial toggle survived restart. Gathering, explicit tracking and resuming from live stock passed.');
}, { layout: 0, settingsFrom });
