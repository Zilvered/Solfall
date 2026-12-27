// Fresh valley. Check what the field HUD displays against the pack and world actions.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';

await withGame(async game => {
  const { step } = game;
  async function capture() {
    const png = readFileSync(await game.capture());
    if (process.env.SOLFALL_MCP_SMALL === '1') {
      assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [800, 500]);
    }
  }
  const { aim, take, press, trip } = controls(game);
  function slot(s, index, item, count) {
    const hud = s.field.hud;
    assert.ok(hud.visible && !s.pack && !s.paused);
    assert.equal(s.field.items[item] ?? 0, count);
    assert.equal(hud.slots[index].item, item);
    assert.equal(hud.slots[index].count, count);
    return hud.slots[index];
  }
  async function bind(key, item) {
    await step(1, ['Shift', key]);
    const s = await step(3);
    assert.equal(s.field.pack.shortcuts[key === '0' ? 9 : Number(key) - 1], item);
  }
  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; i < 120 && s.saves.busy; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
    return s;
  }

  const start = await step(30);
  assert.ok(start.hidden && start.low && !start.pack && !start.paused);
  assert.deepEqual(start.field.items, {});
  assert.ok(start.field.hud.visible && !start.field.hud.packVisible);
  assert.deepEqual(start.field.hud.slots, Array(10).fill(null));
  await capture();
  if (start.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 4, 'E');
  await aim(-1.16, 0.18, -4.6);
  await take('Stone', 4, 'E');
  await press('R');
  await step(35, ['W']);
  await aim(3.12, 0.42, -6.9);
  await take('Fiber', 4, 'E');

  const open = await press('Tab');
  assert.ok(open.pack && open.field.hud.packVisible && !open.field.hud.visible);
  await bind('0', 'Wood');
  await take('Stone pick', 1, '1');
  assert.equal((await press('Q')).field.pack.selected, 'Stone pick'); // Tools
  await bind('2', 'Stone pick');
  assert.equal((await press('P')).field.pack.pinned, 'Stone pick');
  const ready = await press('Escape');
  assert.equal(ready.field.hud.pinned, 'Stone pick');
  assert.equal(slot(ready, 1, 'Stone pick', 1).uses, 192);
  slot(ready, 9, 'Wood', 2);
  await capture();

  // From the world, 2 should select the pick without spending the last two wood.
  const selected = await press('2');
  assert.ok(selected.pack && !selected.field.hud.visible);
  assert.equal(selected.field.pack.selected, 'Stone pick');
  assert.deepEqual(selected.field.items, ready.field.items);
  await take('Hammer', 1, '2');
  const empty = await press('Escape');
  slot(empty, 9, 'Wood', 0);
  assert.ok(slot(empty, 1, 'Stone pick', 1).active);
  const missing = await press('0');
  assert.ok(!missing.pack && missing.field.hud.visible);
  assert.match(missing.field.message, /Wood.*None in pack/);

  await trip(...start.copper);
  const mined = await take('Copper ore', 64);
  assert.equal(mined.field.wear, 64);
  assert.equal(slot(mined, 1, 'Stone pick', 1).uses, 128);
  await capture();
  const debug = await press('F3');
  assert.ok(debug.debug && debug.field.hud.visible);
  assert.equal(debug.field.hud.pinned, 'Stone pick');
  await capture();
  await press('F3');

  // Change the pin and break the only pick before restoring the partially used one.
  assert.equal((await checkpoint('F6')).saves.saved, 1);
  await press('2');
  await press('P');
  assert.equal((await press('Escape')).field.hud.pinned, null);
  await take('Copper ore', 128);
  const broken = await take('Copper ore', 192);
  const wornOut = slot(broken, 1, 'Stone pick', 0);
  assert.equal(wornOut.uses, null);
  assert.ok(!wornOut.active);
  await capture();
  const restored = await checkpoint('F9');
  assert.equal(restored.saves.restores, 1);
  assert.deepEqual(restored.field.items, mined.field.items);
  assert.equal(restored.field.wear, 64);
  const recovered = slot(restored, 1, 'Stone pick', 1);
  assert.equal(recovered.uses, 128);
  assert.ok(!recovered.active);
  assert.equal(restored.field.hud.pinned, 'Stone pick');
  slot(restored, 9, 'Wood', 0);

  const guide = await press('J');
  assert.ok(guide.guide.open && !guide.field.hud.visible);
  assert.ok((await press('Escape')).field.hud.visible);
  const paused = await press('Escape');
  assert.ok(paused.paused && !paused.field.hud.visible);
  assert.ok((await press('Escape')).field.hud.visible);

  // Machine selection keeps the number row even with an occupied shortcut.
  await press('R');
  await aim(1.72, 0.16, -3.3);
  const supplies = await take('Wood', 4, 'E');
  slot(supplies, 9, 'Wood', 4);
  await aim(-4, 0, 0);
  await press('B');
  const preview = await press('2');
  assert.equal(preview.field.workshop.building, 'Hearth');
  assert.ok(!preview.pack && preview.field.hud.visible);
  await press('1');
  await press('E');
  slot(await aim(-4, 0.7, 0), 9, 'Wood', 0);
  await capture();
  const bench = await press('F');
  assert.ok(bench.console.open && !bench.field.hud.visible && !bench.field.hud.packVisible);
  assert.ok((await press('Escape')).field.hud.visible);
  // Visit the production card with navigation, pin, stock and progress all live.
  const guideAtBench = await press('J');
  assert.equal(guideAtBench.guide.title, 'Hearth');
  assert.equal((await press('Up')).guide.title, 'Workbench');
  const waypoint = await press('Enter');
  assert.ok(waypoint.guide.visible && waypoint.guide.aimed);
  await aim(-1.16, 0.18, -4.6);
  assert.ok((await press('G')).field.items.Stone >= 8);
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 4, 'E');
  await aim(4, 0, 2);
  await press('B');
  await press('2');
  await press('E');
  const placed = await aim(4, 0.8, 2);
  function hearth(s) {
    const shop = s.field.workshop;
    const unit = shop.stations.find(m => m.id === shop.target);
    assert.equal(unit?.kind, 'Hearth');
    assert.ok(s.field.hud.visible && s.guide.visible);
    return unit;
  }
  assert.match(hearth(placed).status, /Copper ore/);
  await press('E');
  const working = await step(90);
  assert.ok(hearth(working).running && hearth(working).progress > 0);
  assert.equal(working.field.hud.pinned, 'Stone pick');
  slot(working, 9, 'Wood', 0);
  await capture();
  const pausedHearth = hearth(await press('P'));
  assert.ok(pausedHearth.paused);
  assert.equal(hearth(await step(30)).progress, pausedHearth.progress);
  await capture();
  await press('P');
  const readyOutput = hearth(await step(240)).output.Copper;
  assert.ok(readyOutput > 0);
  assert.ok((await press('Z')).field.items.Copper >= readyOutput);
  console.log('Field HUD passed. Pack shortcuts, wear, restore, panel priority and hearth output.');
}, { layout: 0 });
