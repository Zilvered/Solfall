// Only player inputs change settings. Each launch starts with a fresh valley and private saves.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
if (process.argv.includes('--720')) process.env.SOLFALL_MCP_720 = '1';
const small = process.env.SOLFALL_MCP_SMALL === '1';
const hd = process.env.SOLFALL_MCP_720 === '1';
assert.ok(!(small && hd), 'Choose one capture size');
const windowSize = small ? [800, 500] : hd ? [1280, 720] : [960, 540];

let sha256;
async function replay(stage, { settingsFrom, lowGraphics = false }, check) {
  let file;
  await withGame(async game => {
    sha256 ??= game.sha256;
    assert.equal(game.sha256, sha256, 'Executable changed during restart');
    file = join(game.cwd, 'saves', 'settings.sav');
    const report = { stage, sha256, views: {} };
    async function shot(label, s) {
      assert.ok(s.hidden && !s.busy, label);
      const path = await game.capture();
      const png = readFileSync(path);
      const size = [png.readUInt32BE(16), png.readUInt32BE(20)];
      assert.deepEqual(size, windowSize, label);
      assert.ok(png.length > 1000, label);
      report.views[label] = { file: basename(path), size, ...s };
      writeFileSync(join(game.cwd, 'graphics.json'), JSON.stringify(report, null, 2));
      return png;
    }
    const start = await game.step(30);
    assert.ok(start.hidden && !start.paused && start.grounded);
    assert.deepEqual(start.field.items, {});
    await check(game, start, shot, file);
  }, { layout: 0, settingsFrom, lowGraphics });
  console.log('Graphics check passed', stage);
  return file;
}

// Compare the live camera, lights and vegetation with the requested settings.
function rendered(s, video) {
  const g = s.graphics;
  assert.equal(g.samples, video.aa === 'Msaa4' ? 4 : 1);
  assert.equal(g.fxaa, video.aa === 'Fxaa');
  for (const key of ['hdr', 'vsync', 'shadows']) assert.equal(g[key], video[key], key);
  assert.equal(g.shadow_size, video.shadows ? video.shadow_size : 512);
  if (video.shadows) {
    // Bevy derives the far cascade bound in single precision.
    assert.ok(Math.abs(g.shadow_distance - video.shadow_distance) < 0.001,
      'Shadow distance ' + g.shadow_distance + ' m, expected ' + video.shadow_distance + ' m');
    assert.equal(g.cascades, video.cascades);
    assert.equal(g.filter, video.filter);
  }
  const v = g.vegetation;
  assert.ok(v.pending === 0 && v.detailed > 0, JSON.stringify(v));
  assert.equal(v.grass > 0, video.grass_distance > 0);
  assert.equal(v.shadows > 0, video.vegetation_shadows);
}

let original, saved;
const settings = await replay('menu', { lowGraphics: true }, async (game, start, shot, file) => {
  original = start.graphics.active;
  assert.equal(original.preset, 'Low');
  rendered(start, original);
  await shot('spawn', start);
  const { press, aim, take } = controls(game);
  if (start.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 12);
  await aim(-4, 0, 0);
  await press('B');
  await press('1');
  const built = await press('E');
  assert.equal(built.field.workshop.stations[0].kind, 'Workbench');
  await game.step(10, ['W']);
  await aim(-4, 0.7, 0);
  const before = await take('Plank', 4, 'C');
  const low = await shot('before', before);
  const pause = await press('Escape');
  assert.ok(pause.paused);
  await shot('pause', pause);

  async function edit(row, key) {
    let s = await game.state();
    for (let n = 0; n < 12 && s.graphics.selected !== row; n++) {
      s = await press((row - s.graphics.selected + 12) % 12 <= 6 ? 'Down' : 'Up');
    }
    assert.equal(s.graphics.selected, row);
    return press(key);
  }
  async function preview(label, draft) {
    await press('Enter');
    const s = await game.step(36);
    assert.ok(s.paused && s.graphics.confirming);
    assert.ok(!existsSync(file), 'Preview persisted before confirmation');
    rendered(s, draft);
    await shot(label, s);
    return s;
  }

  // Drive real hit tests through Bevy touch events in the hidden window.
  // Match the scale used by the three supported screenshot sizes.
  const [width, height] = windowSize;
  const scale = hd ? 0.8 : 0.6;
  const tap = (x, y) => game.perform({ op: 'tap', position: [x, y] });
  const panel = (x, y) => tap(width / 2 + (x - 570) * scale, height / 2 + (y - 379) * scale);
  const open = await tap(158 * scale, height / 2 - 36 * scale);
  assert.ok(open.graphics.open && open.paused, 'Pause shortcut');
  async function sunlight(label, enabled) {
    // Both shots are the same paused view with the same countdown.
    await panel(648, 245); // VSync off for both previews
    if (!enabled) await panel(648, 298); // Dynamic shadows
    const apply = await panel(995, 701);
    assert.ok(apply.graphics.confirming, label);
    const scene = await game.step(42);
    rendered(scene, { ...original, vsync: false, shadows: enabled });
    const image = await shot(label, scene);
    const back = await tap(width / 2 + 173 * scale, height - 87 * scale);
    assert.ok(back.graphics.open && !back.graphics.confirming, 'Revert');
    assert.deepEqual(back.graphics.active, original);
    return image;
  }
  const cast = await sunlight('sun', true);
  assert.ok(!cast.equals(await sunlight('noSun', false)), 'Expected a shadow on the ground');
  const close = await panel(788, 701);
  assert.ok(close.paused && !close.graphics.open, 'Cancel');

  const menu = await press('G');
  assert.ok(menu.graphics.open && menu.paused);
  assert.deepEqual(menu.graphics.draft, original);
  await shot('advanced', menu);
  const noop = await press('Enter');
  assert.ok(noop.graphics.open && !noop.graphics.confirming);
  const aa = await edit(1, 'Right');
  assert.deepEqual(aa.graphics.draft, { ...original, preset: 'Custom', aa: 'Fxaa' });
  await edit(3, 'Right');
  const reset = await edit(1, 'R');
  assert.deepEqual(reset.graphics.draft, { ...original, preset: 'Custom', aa: 'Msaa4', vsync: false });
  rendered(reset, original);
  assert.equal((await edit(2, 'Right')).graphics.draft.hdr, true);
  assert.equal((await edit(8, 'Right')).graphics.draft.filter, 'Gaussian');
  assert.equal((await edit(11, 'Right')).graphics.draft.vegetation_shadows, true);
  const map = await edit(5, 'Right');
  await shot('map', map);
  const shadows = map.graphics.draft;
  assert.equal(shadows.shadow_size, 2048);
  const off = await edit(4, 'Right');
  assert.deepEqual(off.graphics.draft, { ...shadows, shadows: false });
  const disabled = await edit(5, 'Right');
  assert.deepEqual(disabled.graphics.draft, off.graphics.draft);
  await shot('disabled', disabled);
  const cancel = await press('Escape');
  assert.ok(cancel.paused && !cancel.graphics.open);
  assert.deepEqual(cancel.graphics.active, original);

  await press('G');
  const high = (await press('Backspace')).graphics.draft;
  assert.equal(high.preset, 'High');
  await preview('defaults', high);
  const revert = await press('Escape');
  assert.ok(revert.graphics.open && !revert.graphics.confirming);
  assert.deepEqual(revert.graphics.draft, original);
  assert.deepEqual(revert.graphics.active, original);
  rendered(await game.step(30), original);

  const potato = (await edit(0, 'Left')).graphics.draft;
  assert.equal(potato.preset, 'Potato');
  await preview('minimum', potato);
  // Enter and preview() consumed 40 of the 900 confirmation frames.
  await game.step(600);
  assert.ok((await game.step(257)).graphics.confirming, 'Reverted before 15 seconds');
  const timeout = await game.step(30);
  assert.ok(timeout.graphics.open && !timeout.graphics.confirming);
  assert.deepEqual(timeout.graphics.draft, original);
  assert.deepEqual(timeout.graphics.active, original);
  rendered(timeout, original);
  await shot('timeout', timeout);

  await press('Backspace');
  await edit(1, 'Left');
  await edit(3, 'Right');
  await edit(6, 'Right');
  await edit(7, 'Right');
  await edit(9, 'Right');
  await edit(9, 'Right');
  saved = (await edit(10, 'Right')).graphics.draft;
  assert.deepEqual(saved, { ...high, preset: 'Custom', aa: 'Fxaa', vsync: false,
    shadow_distance: 48, cascades: 3, detail_distance: 250, grass_distance: 0 });
  const custom = await preview('custom', saved);
  assert.ok(custom.graphics.vegetation.detailed > start.graphics.vegetation.detailed);
  const s = await press('Enter');
  assert.ok(s.paused && !s.graphics.open && !s.graphics.confirming, s.graphics.message);
  assert.deepEqual(s.graphics.active, saved);
  assert.equal(s.field.ticks, pause.field.ticks, 'Factory advanced while paused');
  assert.deepEqual(s.field.items, before.field.items);
  await shot('confirmedPause', s);
  const world = await press('Escape');
  assert.ok(!world.paused);
  assert.deepEqual(world.feet, before.feet);
  assert.equal(world.pitch, before.pitch);
  assert.equal(world.yaw, before.yaw);
  assert.ok(!low.equals(await shot('after', world)), 'Expected a visible difference');
  const after = await take('Plank', 8, 'C');
  assert.equal(after.field.items.Wood, 6);
  const walk = await game.step(60, ['W']);
  assert.notDeepEqual(walk.feet, after.feet);
  assert.equal(walk.field.ticks - after.field.ticks, 20);
  await shot('production', walk);
});

await replay('restart', { settingsFrom: settings }, async (_game, start, shot) => {
  assert.deepEqual(start.graphics.active, saved);
  rendered(start, saved);
  await shot('restored', start);
});

// The launch override must leave the copied Custom settings intact on exit.
const confirmed = readFileSync(settings);
const override = await replay('override', { settingsFrom: settings, lowGraphics: true }, async (game, start, shot) => {
  assert.deepEqual(start.graphics.active, original);
  rendered(start, original);
  await shot('override', start);
  const { press } = controls(game);
  await press('Escape');
  const notice = await press('G');
  assert.match(notice.graphics.message, /this launch/i);
  // Explicit Apply is allowed even without further edits. A held key cannot keep it.
  const held = await game.step(30, ['Enter']);
  assert.ok(held.graphics.confirming && held.paused);
  await game.step(1);
  const cancelled = await press('Escape');
  assert.ok(cancelled.graphics.open && !cancelled.graphics.confirming);
  assert.deepEqual(cancelled.graphics.active, original);
});
assert.deepEqual(readFileSync(override), confirmed, 'Low launch overwrote saved Custom settings');

// Never damage the saved preferences. Seed a separate valley with a truncated copy.
const broken = join(dirname(settings), 'truncated.sav');
const bytes = confirmed.subarray(0, 8);
writeFileSync(broken, bytes, { flag: 'wx' });
const failed = await replay('damaged', { settingsFrom: broken }, async (game, start, shot) => {
  const { press } = controls(game);
  assert.equal(start.graphics.active.preset, 'Low');
  rendered(start, start.graphics.active);
  await press('Escape');
  const warning = await press('G');
  assert.ok(warning.graphics.open);
  assert.match(warning.graphics.message, /settings/i);
  await shot('warning', warning);
  await press('Right');
  assert.ok((await press('Enter')).graphics.confirming);
  await press('Enter');
  const blocked = await game.step(30);
  assert.ok(blocked.paused && blocked.graphics.open && !blocked.graphics.confirming);
  assert.match(blocked.graphics.message, /repair settings\.sav/i);
  assert.deepEqual(blocked.graphics.active, start.graphics.active);
  rendered(blocked, start.graphics.active);
  await shot('saveFailed', blocked);
});
assert.deepEqual(readFileSync(failed), bytes, 'Invalid settings were overwritten');
