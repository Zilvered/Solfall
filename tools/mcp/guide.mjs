// Start empty. The guide supplies every gathering coordinate, including the aim height.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

const small = process.argv.includes('--small') || process.env.SOLFALL_MCP_SMALL === '1';
if (small) process.env.SOLFALL_MCP_SMALL = '1';

const titles = [
  'Workbench', 'Stone pick', 'Hearth', 'Smelt copper', 'Smelt tin', 'Bronze blend',
  'Cast bronze', 'Water pail', 'Boiler', 'Steam crusher', 'Steam pipe', 'Double copper',
];

function screen(s, expected = 'world') {
  const w = s.field.workshop;
  const panels = {
    guide: s.guide.open, pack: s.pack, console: s.console.open, pause: s.paused,
    construction: s.site.instructions, placement: w.building, routing: w.source !== null,
  };
  const open = Object.keys(panels).filter(key => panels[key]);
  assert.deepEqual(open, expected === 'world' ? [] : [expected], 'Unexpected menu at frame ' + s.frame);
  if (expected !== 'world') assert.equal(s.guide.visible, false, 'Compass over ' + expected);
  return s;
}

function page(s, selected) {
  screen(s, 'guide');
  assert.equal(s.guide.selected, selected);
  assert.equal(s.guide.title, titles[selected]);
  assert.ok(s.guide.action.trim());
  return s.guide;
}

function objective(s, goal, costs) {
  const entry = page(s, goal);
  assert.equal(entry.goal, goal);
  assert.deepEqual(Object.fromEntries(entry.costs.map(c => [c.item, c.need])), costs);
  for (const c of entry.costs) assert.equal(c.have, s.field.items[c.item] ?? 0, c.item);
  return entry;
}

function bearing(s, name) {
  const route = s.guide.route;
  assert.ok(s.guide.tracked && s.guide.visible && route, 'Missing route to ' + name);
  assert.equal(route.name, name);
  const [x, y, z] = route.position.map((v, i) => v - s.feet[i]);
  const range = Math.hypot(x, z);
  const heading = Math.atan2(x, -z) * 180 / Math.PI;
  const turn = (heading + s.yaw + 540) % 360 - 180;
  const pitch = Math.atan2(y - 1.65, range) * 180 / Math.PI;
  assert.equal(route.bearing, ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'][Math.round(heading / 45 + 8) % 8]);
  assert.ok(Math.abs(route.meters - range) < 0.02, 'Distance to ' + name);
  assert.ok(Math.abs(route.turn - turn) < 0.1, 'Turn to ' + name);
  assert.ok(Math.abs(route.pitch - pitch) < 0.1, 'Pitch to ' + name);
  return route;
}

await withGame(async game => {
  const { step, capture, cwd, sha256 } = game;
  const { press, aim, take } = controls(game);
  const evidence = { sha256, layout: 0, views: {} };
  async function shot(name, s) {
    assert.ok(s.hidden && !s.busy);
    const path = await capture();
    const png = readFileSync(path);
    const size = [png.readUInt32BE(16), png.readUInt32BE(20)];
    const expected = process.env.SOLFALL_MCP_720 === '1' ? [1280, 720] : small ? [800, 500] : [960, 540];
    assert.deepEqual(size, expected, name);
    evidence.views[name] = { file: basename(path), size, ...s };
    writeFileSync(join(cwd, 'guide.json'), JSON.stringify(evidence, null, 2));
  }
  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; s.saves.busy && i < 90; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, JSON.stringify(s.saves));
    return screen(s);
  }
  async function track(name) {
    return bearing(screen(await press('Enter')), name).position;
  }
  async function sight(name, position) {
    const aimed = screen(await aim(...position));
    assert.deepEqual(bearing(aimed, name).position, position);
    assert.ok(aimed.guide.aimed && aimed.field.target !== null, 'No gathering target at ' + name);
    return aimed;
  }

  const start = screen(await step(30));
  assert.equal(start.frame, 30);
  assert.equal(start.low, !process.argv.includes('--default-graphics'));
  assert.ok(start.hidden && !start.guide.tracked);
  assert.deepEqual(start.field.items, {});
  assert.deepEqual(start.field.workshop.stations, []);
  if (start.smooth) assert.equal((await press('F4')).smooth, false);

  const pick = { Stone: 3, Wood: 2, Fiber: 1 };
  const opening = await press('J');
  assert.equal(objective(opening, 0, { Wood: 4 }).preview.name, 'Fallen branch');
  await shot('opening', opening);
  assert.equal(page(await press('Down'), 1).preview.name, 'Fallen branch');
  const second = page(await press('Right'), 1);
  assert.equal(second.focus, 1);
  assert.equal(second.preview.name, 'Loose stone');
  assert.equal(page(await press('Left'), 1).focus, 0);
  for (let i = 2; i < titles.length; i++) page(await press('Down'), i);
  page(await press('Up'), titles.length - 2);
  assert.equal(page(await press('Home'), 0).preview.name, 'Fallen branch');
  const follow = screen(await press('T'));
  assert.match(follow.guide.following, /wood/);
  assert.ok(!follow.guide.visible && !follow.guide.tracked);
  assert.equal(follow.guide.route, null);
  page(await press('J'), 0);

  // Pin an actual log and approach it. Opening the guide must gate camera, reset,
  // movement and harvesting while the workshop simulation continues ticking.
  const wood = await track('Fallen branch');
  const first = await sight('Fallen branch', wood);
  assert.equal(first.guide.following, null);
  await step(12, ['W']);
  const close = await sight('Fallen branch', wood);
  assert.ok(close.guide.route.meters < first.guide.route.meters - 0.5);
  await shot('on-target', close);
  assert.equal((await step(1, ['C'])).field.items.Wood, 4);
  page(await step(1, ['C', 'J', 'G']), 0);
  const held = await step(25, ['Shift', 'W', 'Space', 'C', 'R'], [8, -3]);
  page(held, 0);
  assert.ok(held.field.ticks > close.field.ticks);
  assert.equal(held.field.target, null);
  assert.deepEqual(held.field.items, { Wood: 4 });
  assert.deepEqual(held.feet, close.feet);
  assert.equal(held.yaw, close.yaw);
  assert.equal(held.pitch, close.pitch);
  await step(1, ['Escape', 'C', 'G', 'W']);
  const back = screen(await step(25, ['C', 'W']));
  assert.deepEqual(back.feet, close.feet);
  assert.deepEqual(back.field.items, held.field.items);
  assert.equal(back.guide.aimed, true);
  page(await press('J'), 0);
  const cleared = page(await press('Backspace'), 0);
  assert.equal(cleared.route, null);
  assert.equal(cleared.tracked, false);
  screen(await press('J'));

  const stocked = await take('Wood', 12);
  await press('R');
  page(await press('J'), 0);
  screen(await press('T'));
  const plans = await press('J');
  assert.match(plans.guide.following, /B.*1.*E/);
  assert.match(objective(plans, 0, { Wood: 4 }).action, /B.*1.*E/);
  await shot('workbench', plans);
  assert.equal(page(await press('Enter'), 0).preview, null, 'No bench to track before placement');
  assert.equal((await checkpoint('F6')).saves.saved, 1);
  screen(await press('Escape'), 'pause');
  screen(await press('J'), 'pause');
  screen(await press('Escape'));

  // The guide leaves construction and placement intact. A hand bench has no routing mode.
  await aim(-4, 0, 0);
  await press('H');
  screen(await press('J'), 'construction');
  screen(await press('Escape'));
  await press('B');
  await press('1');
  const plan = screen(await press('J'), 'placement').field.workshop;
  assert.equal(plan.building, 'Workbench');
  assert.match(plan.instructions, /Ready to place/);
  const built = await press('E');
  assert.equal(built.field.items.Wood, 8);
  assert.match(built.guide.following, /stone/i);
  const [bench] = built.field.workshop.stations;
  assert.equal(bench.kind, 'Workbench');
  assert.equal((await aim(-4, 0.7, 0)).field.workshop.target, bench.id);
  const manual = screen(await press('X'));
  assert.equal(manual.field.workshop.source, null);
  assert.match(manual.field.message, /manual.*no connection ports/i);


  assert.equal(objective(await press('J'), 1, pick).preview.name, 'Loose stone');
  const stone = await track('Loose stone');
  await sight('Loose stone', stone);
  const mined = await take('Stone', 32);
  assert.notDeepEqual(mined.guide.route.position, stone, 'Still pointing at the depleted stone');
  await press('R');
  const missing = await press('J');
  assert.equal(objective(missing, 1, pick).preview.name, 'Fiber');
  await shot('missing-fiber', missing);
  const guided = screen(await press('T'));
  assert.equal(guided.guide.route, null);
  assert.match(guided.guide.following, /fiber/i);
  const fiber = missing.guide.preview.position;
  await shot('toward-fiber', await game.state());
  await step(35, ['W']);
  assert.ok(screen(await aim(...fiber)).field.target !== null);
  const supplied = await take('Fiber', 16);
  assert.equal(supplied.guide.route, null);
  assert.match(supplied.guide.following, /Right-click.*Workbench.*Stone pick/);
  const ready = await press('J');
  assert.match(objective(ready, 1, pick).action, /Right-click.*Workbench.*Stone pick/);
  assert.equal(ready.guide.preview.name, 'Workbench #' + bench.id);
  await shot('pick-ready', ready);
  screen(await press('Escape'));

  screen(await press('Tab'), 'pack');
  screen(await press('J'), 'pack');
  await press('V');
  const crafted = await take('Stone pick', 1, '1');
  assert.deepEqual(crafted.field.items, { Wood: 6, Stone: 29, Fiber: 15, 'Stone pick': 1 });
  screen(await press('Escape'));
  await press('R');
  assert.equal((await aim(-4, 0.7, 0)).field.workshop.target, bench.id);
  const recipes = screen(await press('I'), 'pack');
  assert.equal(recipes.field.crafting.recipe, 'Stone pick');
  assert.equal(screen(await press('J'), 'pack').field.crafting.recipe, 'Stone pick');
  const made = screen(await press('8'), 'pack');
  assert.equal(made.field.items.Plank, 4);
  screen(await press('Escape'));
  const next = await press('J');
  assert.match(objective(next, 2, { Stone: 8 }).action, /B.*2.*E/);
  await shot('hearth', next);

  // A placed bench is now a valid destination. Restoring the pre-build world
  // must clear both the panel and the old station pin, then recalculate the goal.
  page(await press('Up'), 1);
  page(await press('Up'), 0);
  const [x, , z] = await track('Workbench #' + bench.id);
  assert.deepEqual([x, z], [-4, 0]);
  page(await press('J'), 2);
  const restored = await checkpoint('F9');
  assert.equal(restored.saves.restores, 1);
  assert.deepEqual(restored.field.items, stocked.field.items);
  assert.deepEqual(restored.field.workshop.stations, []);
  assert.equal(restored.guide.route, null);
  assert.equal(restored.guide.tracked, false);
  objective(await press('J'), 0, { Wood: 4 });
  console.log('Field guide passed', { frame: restored.frame, goods: made.field.items });
}, { layout: 0 });
