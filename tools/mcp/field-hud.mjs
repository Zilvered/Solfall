// Fresh valley. Check what the field HUD displays against the pack and world actions.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { controls, finishPick, starterBench } from './field-kit.mjs';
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
  await take('Wood', 4, 'C');
  await take('Wood', 8, 'C');
  await aim(-1.16, 0.18, -4.6);
  await take('Stone', 4, 'C');
  await press('R');
  await step(35, ['W']);
  await aim(3.12, 0.42, -6.9);
  await take('Fiber', 4, 'C');

  const benchId = await starterBench(game);
  const open = await press('Tab');
  assert.ok(open.pack && open.field.hud.packVisible && !open.field.hud.visible);
  await press('V');
  await press('W');
  await take('Stone pick', 1, '1');
  await press('Tab');
  await press('B');
  await press('Down');
  assert.equal((await press('Right')).field.pack.selected, 'Stone pick');
  assert.equal((await press('P')).field.pack.pinned, 'Stone pick');
  await press('B');
  const ready = await press('Escape');
  assert.equal(ready.field.hud.pinned, 'Stone pick');
  assert.equal(slot(ready, 0, 'Stone pick', 1).uses, 384);
  await capture();
  // Select an empty hand, then the pick. Neither should open a menu or craft.
  const empty = await press('0');
  assert.ok(!empty.pack && empty.field.hud.visible && empty.field.pack.held === null);
  const selected = await press('1');
  assert.ok(!selected.pack && slot(selected, 0, 'Stone pick', 1).active);
  assert.deepEqual(selected.field.items, ready.field.items);
  await press('V');
  await press('W');
  await take('Hammer', 1, '7');
  await press('V');
  await press('1');
  await trip(...start.copper);
  const mined = await take('Copper ore', 64);
  assert.equal(mined.field.wear, 64);
  assert.equal(slot(mined, 0, 'Stone pick', 1).uses, 320);
  await capture();
  const debug = await press('F3');
  assert.ok(debug.debug && debug.field.hud.visible);
  assert.equal(debug.field.hud.pinned, 'Stone pick');
  await capture();
  await press('F3');

  // Change the pin and break the only pick before restoring the partially used one.
  assert.equal((await checkpoint('F6')).saves.saved, 1);
  await press('E');
  await press('P');
  assert.equal((await press('Escape')).field.hud.pinned, null);
  const broken = await finishPick(game);
  assert.equal(broken.field.hud.slots[0], null);
  assert.equal(broken.field.pack.held, null);
  await capture();
  const restored = await checkpoint('F9');
  assert.equal(restored.saves.restores, 1);
  assert.deepEqual(restored.field.items, mined.field.items);
  assert.equal(restored.field.wear, 64);
  const recovered = slot(restored, 0, 'Stone pick', 1);
  assert.equal(recovered.uses, 320);
  assert.ok(recovered.active);
  assert.equal(restored.field.hud.pinned, 'Stone pick');

  const guide = await press('J');
  assert.ok(guide.guide.open && !guide.field.hud.visible);
  assert.ok((await press('Escape')).field.hud.visible);
  const paused = await press('Escape');
  assert.ok(paused.paused && !paused.field.hud.visible);
  assert.ok((await press('Escape')).field.hud.visible);

  // Machine selection keeps the number row even with an occupied shortcut.
  await press('R');
  await aim(0, 0, 4);
  await press('B');
  const preview = await press('2');
  assert.equal(preview.field.workshop.building, 'Hearth');
  assert.ok(!preview.pack && preview.field.hud.visible);
  assert.equal((await press('1')).field.workshop.building, 'Workbench');
  assert.ok(!(await press('Escape')).paused);
  const placedBench = await aim(-4, 0.7, 0);
  assert.equal(placedBench.field.workshop.target, benchId);
  assert.equal(placedBench.field.items.Wood, undefined);
  const [title, cost, shortcuts] = placedBench.field.workshop.instructions.split('\n');
  assert.match(title, /^Workbench +\/ +4 Plank +· +Need 1 more Wood$/);
  assert.match(cost, /Cost +1 Wood/);
  assert.match(shortcuts, /right-click.*Crafting.*Move/);
  await capture();
  const bench = await game.perform({op:'step',frames:2,pointer:[0.5,0.5],right:true});
  assert.ok(bench.pack && bench.field.crafting?.bench && !bench.console.open);
  assert.equal(bench.field.crafting.recipe, 'Stone pick');
  assert.ok(!bench.field.hud.visible && !bench.field.hud.packVisible);
  assert.ok((await press('Escape')).field.hud.visible);
  // Visit the production card with navigation, pin, stock and progress all live.
  const guideAtBench = await press('J');
  assert.equal(guideAtBench.guide.title, 'Hearth');
  assert.equal((await press('Up')).guide.title, 'Stone pick');
  assert.equal((await press('Up')).guide.title, 'Workbench');
  const waypoint = await press('Enter');
  assert.ok(waypoint.guide.visible && waypoint.guide.aimed);
  await press('J');
  const next = await press('T');
  assert.match(next.guide.following, /stone.*hearth/);
  assert.equal(next.guide.route, null);
  assert.ok(!next.guide.tracked && !next.guide.visible);
  await aim(-1.16, 0.18, -4.6);
  assert.ok((await press('G')).field.items.Stone >= 8);
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 4, 'C');
  await aim(4, 0, 2);
  await press('B');
  await press('2');
  await press('E');
  const placed = await aim(4, 0.8, 2);
  function hearth(s) {
    const shop = s.field.workshop;
    const unit = shop.stations.find(m => m.id === shop.target);
    assert.equal(unit?.kind, 'Hearth');
    assert.ok(s.field.hud.visible && !s.guide.visible);
    return unit;
  }
  assert.match(hearth(placed).status, /Copper ore/);
  assert.match(placed.guide.stepHeading, /SMELT COPPER +0\/12/);
  await press('C');
  const working = await step(90);
  assert.ok(hearth(working).running && hearth(working).progress > 0);
  assert.match(working.guide.following, /Next in [1-5]s/);
  assert.doesNotMatch(working.guide.following, /Collect/);
  assert.equal(working.field.hud.pinned, 'Stone pick');
  assert.equal(working.field.items.Wood, undefined);
  await capture();
  const stopped = await press('P');
  const pausedHearth = hearth(stopped);
  assert.match(stopped.guide.following, /Resume/);
  assert.ok(pausedHearth.paused);
  assert.equal(hearth(await step(30)).progress, pausedHearth.progress);
  await capture();
  await press('P');
  const finished = await step(240);
  assert.match(finished.guide.following, /Right-click the hearth.*Shift-click Output/);
  const readyOutput = hearth(finished).output.Copper;
  assert.ok(readyOutput > 0);
  const panel = await game.perform({op:'step',frames:2,pointer:[0.5,0.5],right:true});
  assert.ok(panel.console.open && panel.field.hud.packVisible);
  await step(2);
  await game.perform({op:'step',frames:1,pointer:[0.75,0.13],left:true,keys:['Shift']});
  await step(2);
  const collected = await press('Escape');
  assert.ok(!collected.console.open && !collected.paused);
  assert.ok(collected.field.items.Copper >= readyOutput);
  assert.ok(collected.guide.stepHeading.endsWith(' ' + collected.field.items.Copper + '/12'));
  await capture();
  const later = await step(310);
  assert.ok(hearth(later).output.Copper > 0);
  assert.doesNotMatch(later.field.objective ?? '', /ready at|ready to collect/i);
  assert.doesNotMatch(later.guide.following, /ready at|ready to collect/i);
  assert.doesNotMatch(later.guide.following, /Right-click|\bZ\b/);
  await capture();
  console.log('Field HUD passed. Pack shortcuts, wear, restore, panel priority and one-time hearth guidance.');
}, { layout: 0 });
