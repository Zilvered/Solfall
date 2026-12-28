// Virtual keys only. Restart in another empty valley with just the saved preferences.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { checkpoint } from './progress/industrial.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
if (process.argv.includes('--720')) process.env.SOLFALL_MCP_720 = '1';
const hd = process.env.SOLFALL_MCP_720 === '1';
const small = process.env.SOLFALL_MCP_SMALL === '1';
assert.ok(!(hd && small), 'Choose one window size');
const [w, h, scale] = hd ? [1280, 720, 0.8] : small ? [800, 500, 0.6] : [960, 540, 0.6];
const controlsButton = [scale * (40 + 424) / w, 0.5 + scale * (356 - 392) / h];
const opts = { layout: 0, lowGraphics: true };

async function open(game, click = false) {
  const { press } = controls(game);
  const frozen = await press('Escape');
  assert.ok(frozen.hidden && frozen.low && frozen.paused && !frozen.controlsMenu);
  function page(s) {
    assert.ok(s.paused && !s.pack && !s.saveMenu && !s.graphics.open);
    assert.deepEqual(s.feet, frozen.feet);
    assert.deepEqual(s.field.swing, frozen.field.swing, 'A menu click reached the player');
    assert.equal(s.field.ticks, frozen.field.ticks);
    assert.deepEqual(s.saves, frozen.saves, 'Controls triggered save or load');
    assert.ok(s.controlsMenu, 'Expected the Controls menu');
    return s.controlsMenu;
  }
  async function choose(index, hold = 1) {
    const m = page(await game.state());
    assert.ok(m.rows[index]?.enabled, JSON.stringify(m));
    for (let n = m.selected; n !== index; n += Math.sign(index - n)) {
      page(await press(n < index ? 'Down' : 'Up'));
    }
    assert.equal(page(await game.state()).selected, index);
    await game.step(hold, ['Enter']);
    return game.step(3);
  }
  if (click) {
    await game.perform({ op: 'step', frames: 2, pointer: controlsButton });
    await game.perform({ op: 'step', frames: 6, pointer: controlsButton, left: true });
  }
  const home = page(click ? await game.step(3) : await press('F2'));
  assert.deepEqual(home.rows.map(r => r.name),
    ['Direction keys', 'Jump', 'Sprint', 'Apply and back', 'Cancel']);
  return { home, page, choose };
}

function bindings(menu, arrows) {
  assert.match(menu.rows[0].detail, arrows ? /Up\s+Left\s+Down\s+Right/ : /W\s+A\s+S\s+D/);
  assert.match(menu.rows[1].detail, arrows ? /\bL\b/ : /Space/);
  assert.match(menu.rows[2].detail, /Shift/);
}

async function resume(game, s) {
  assert.ok(s.paused && !s.controlsMenu && !s.saveMenu, 'Expected ordinary pause');
  assert.ok(!(await controls(game).press('Escape')).paused);
}

async function movement(game, arrows) {
  const { press } = controls(game);
  const origin = await press('R');
  const old = await game.step(14, arrows ? ['W', 'Space'] : ['Up', 'L']);
  assert.deepEqual(old.feet, origin.feet, 'Old movement or jump binding still active');
  const sprint = await game.step(15, ['Shift', arrows ? 'Up' : 'W']);
  assert.ok(Math.abs(sprint.feet[2] + 2) < 0.01, 'Expected 2 metres at sprint speed');
  await press('R');
  const jump = await game.step(17, [arrows ? 'L' : 'Space']);
  assert.ok(!jump.grounded && jump.feet[1] > 0.9);
  assert.ok((await game.step(24)).grounded);
}

let settingsFrom;
await withGame(async game => {
  const { press } = controls(game);
  await game.step(20);
  await checkpoint(game, 'F6'); // This world predates the remap.
  const { home, page, choose } = await open(game);
  bindings(home, false);
  console.log('Controls', await game.capture());
  const capture = page(await choose(1, 9)); // Held Enter must not activate Cancel.
  assert.deepEqual(capture.rows.map(r => r.name), ['Cancel']);
  for (const key of ['F6', 'G', 'Ctrl', 'W']) {
    const blocked = page(await press(key));
    assert.equal(blocked.heading, capture.heading);
    assert.match(blocked.note, key === 'W' ? /Forward/i : /unavailable|reserved/i);
  }
  console.log('Jump conflicts with Forward', await game.capture());
  const cancelled = page(await press('Escape'));
  assert.equal(cancelled.selected, 1);
  bindings(cancelled, false);

  await choose(2);
  const sprint = page(await press('L'));
  assert.equal(sprint.selected, 2);
  assert.equal(sprint.rows[2].detail, 'L');
  await choose(0);
  const directions = page(await choose(2));
  assert.deepEqual(directions.rows.map(r => r.name), ['Forward', 'Left', 'Backward', 'Right', 'Back']);
  await choose(0);
  const custom = page(await game.step(9, ['Up']));
  assert.equal(custom.selected, 0, 'A captured Up key scrolled the next menu');
  await game.step(3);
  assert.match(custom.rows[0].detail, /Up/);
  await choose(4);
  await choose(4);
  await resume(game, await choose(4)); // Discard both Forward and Sprint.

  const edit = await open(game, true);
  bindings(edit.home, false);
  await edit.choose(0);
  await edit.choose(1); // Use arrows.
  await edit.choose(1); // Capture Jump.
  const remapped = edit.page(await press('L'));
  assert.equal(remapped.selected, 1);
  bindings(remapped, true);
  console.log('Arrows and L', await game.capture());
  const applied = await edit.choose(3);
  assert.ok(applied.paused && !applied.controlsMenu);
  console.log('Pause with remapped keycaps', await game.capture());
  await resume(game, applied);
  await checkpoint(game, 'F9');
  await movement(game, true);
  const pack = await press('Tab');
  const cursor = await game.step(15, ['Right']);
  assert.ok(cursor.pack && cursor.field.pack.cursor !== pack.field.pack.cursor);
  assert.deepEqual(cursor.feet, pack.feet, 'A pack arrow moved the player');
  settingsFrom = join(game.cwd, 'saves', 'settings.sav');
}, opts);

await withGame(async game => {
  await game.step(20);
  await movement(game, true);
  const { home, page, choose } = await open(game);
  bindings(home, true);
  await choose(0);
  const wasd = page(await choose(0));
  assert.match(wasd.rows[0].detail, /W\s+A\s+S\s+D/);
  assert.equal(wasd.rows[1].detail, 'L', 'The WASD preset must keep the chosen Jump key');
  await choose(0);
  bindings(page(await choose(3)), false);
  console.log('Reset all six', await game.capture());
  await resume(game, await choose(3));
  await movement(game, false);
  console.log('Movement, conflicts, cancel, world load, restart and reset passed', game.sha256);
}, { ...opts, settingsFrom });
