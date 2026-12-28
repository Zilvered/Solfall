// Real hidden UI and profile I/O. This client never polls or opens the sound device.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
if (process.argv.includes('--720')) process.env.SOLFALL_MCP_720 = '1';
const hd = process.env.SOLFALL_MCP_720 === '1';
const small = process.env.SOLFALL_MCP_SMALL === '1';
assert.ok(!(hd && small), 'Choose one window size');
const [w, h, scale] = hd ? [1280, 720, 0.8] : small ? [800, 500, 0.6] : [960, 540, 0.6];
const title = row => [scale * 316 / w, 0.5 + scale * (-97 + row * 82) / h];
const pause = (x, y) => [scale * (40 + x) / w, 0.5 + scale * (y - 392) / h];
const point = (x, y) => [0.5 + scale * (x - 460) / w, 0.5 + scale * (y - 358) / h];
const bar = (row, fraction) => point(312 + 454 * fraction, 161 + 75 * row);
const opts = { layout: 0, lowGraphics: true };
const channels = ['master', 'footstep', 'gathering', 'machinery', 'interaction', 'warning'];
const defaults = [50, 20, 100, 100, 100, 100];
const values = mix => channels.map(name => Math.round(mix[name + '_volume'] * 100));
function draft(s) {
  assert.ok(s.hidden && s.paused && s.audioMenu && !s.title && !s.graphics.open);
  assert.ok(!s.controlsMenu && !s.saveMenu && !s.audioMenu.failed);
  return values(s.audioMenu.draft);
}

async function click(game, pointer, end = pointer) {
  await game.perform({ op: 'step', frames: 2, pointer });
  await game.perform({ op: 'step', frames: 2, pointer, left: true });
  if (end !== pointer) await game.perform({ op: 'step', frames: 3, pointer: end, left: true });
  return game.step(3);
}

let settingsFrom;
await withGame(async game => {
  const { press, aim } = controls(game);
  const start = await game.step(20);
  assert.ok(start.hidden && start.low && start.title && !start.audioMenu);
  assert.deepEqual(values(start.audio), defaults);
  assert.equal((await click(game, title(3))).title.heading, 'Settings');
  const home = await click(game, title(1));
  assert.deepEqual(draft(home), defaults);
  console.log('Audio defaults', await game.capture());
  await press('Left');
  await press('Down');
  await press('Left');
  const changed = await click(game, bar(2, 0.75), bar(2, 0));
  assert.deepEqual(draft(changed), [45, 15, 0, 100, 100, 100]);
  assert.deepEqual(values(changed.audio), defaults, 'Unapplied edits changed playback');
  assert.equal(changed.audioMenu.selected, 2);
  assert.equal(draft(await press('R'))[2], 100);
  await click(game, bar(2, 0));
  await click(game, bar(3, 0.5));
  await press('Down');
  await press('Left');
  await press('Down');
  const edited = await press('Left');
  assert.deepEqual(draft(edited), [45, 15, 0, 50, 95, 95]);
  assert.equal(edited.field.ticks, start.field.ticks);
  console.log('Custom levels', await game.capture());
  const saved = await click(game, point(746, 670));
  assert.ok(!saved.audioMenu && saved.title.heading === 'Settings' && saved.title.selected === 1);
  assert.deepEqual(values(saved.audio), draft(edited));
  settingsFrom = join(game.cwd, 'saves', 'settings.sav');
  const bytes = readFileSync(settingsFrom);
  assert.deepEqual(draft(await press('Enter')), draft(edited));
  assert.deepEqual(draft(await press('Backspace')), defaults);
  const back = await press('Escape');
  assert.deepEqual(values(back.audio), draft(edited));
  assert.deepEqual(readFileSync(settingsFrom), bytes, 'Cancel wrote preferences');
  await press('Escape');
  await click(game, title(1));
  let world = await click(game, title(0));
  for (let i = 0; i < 150 && world.paused; i++) world = await game.step(2);
  assert.ok(!world.paused && !world.title);
  if (world.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  const wood = await press('C');
  assert.ok(wood.field.items.Wood > 0, 'Muting the tool should not prevent gathering');
  const frozen = await press('Escape');
  console.log('Pause shortcuts', await game.capture());
  assert.deepEqual(draft(await click(game, pause(292, 356))), draft(edited));
  const blocked = await game.step(8, ['F2', 'G', 'F6', 'W', 'Space']);
  assert.deepEqual(draft(blocked), draft(edited));
  assert.deepEqual(blocked.feet, frozen.feet);
  assert.equal(blocked.field.ticks, frozen.field.ticks);
  assert.deepEqual(blocked.saves, frozen.saves);
  const muted = await click(game, bar(0, 0));
  assert.equal(draft(muted)[0], 0);
  console.log('Master mute', await game.capture());
  const cancelled = await click(game, point(790, 48));
  assert.ok(cancelled.paused && !cancelled.audioMenu);
  assert.deepEqual(values(cancelled.audio), draft(edited));
  const quick = await click(game, pause(192, 707));
  assert.deepEqual(values(quick.audio), [45, 0, 0, 50, 95, 95]);
  assert.deepEqual(draft(await press('A')), values(quick.audio));
  await press('Right');
  const applied = await press('Enter');
  assert.ok(applied.paused && !applied.audioMenu);
  assert.deepEqual(values(applied.audio), [50, 0, 0, 50, 95, 95]);
}, { ...opts, title: true });

await withGame(async game => {
  const { press } = controls(game);
  const restored = await game.step(20);
  assert.ok(restored.hidden && !restored.paused && !restored.audioMenu);
  assert.deepEqual(values(restored.audio), [50, 0, 0, 50, 95, 95]);
  assert.equal(restored.footsteps, 0);
  assert.deepEqual(restored.field.items, {});
  await press('Escape');
  assert.deepEqual(draft(await press('A')), values(restored.audio));
  assert.deepEqual(draft(await click(game, point(368, 670))), defaults);
  const reset = await press('Enter');
  assert.deepEqual(values(reset.audio), defaults);
  assert.ok(!(await press('Escape')).paused);
  console.log('Audio menu, drag, cancel, isolation, quick slider, restart and reset passed', game.sha256);
}, { ...opts, settingsFrom });
