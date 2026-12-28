// Fresh valley. Check the bench crafting page and a hearth's station tabs.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { step, capture } = game;
  const { press, aim, take } = controls(game);
  async function panel(key, tab) {
    const s = await press(key);
    assert.ok(s.console.open && !s.paused && !s.pack, key);
    assert.equal(s.console.tab, tab, key);
    assert.equal(s.field.hud.packVisible, tab === 'Station', key);
    return s;
  }
  async function crafting(key, recipe) {
    const s = await press(key);
    assert.ok(s.pack && s.field.crafting && !s.console.open && !s.paused, key);
    assert.equal(s.field.crafting.recipe, recipe, key);
    return s;
  }
  async function close() {
    const s = await press('Escape');
    assert.ok(!s.console.open && !s.paused && !s.pack);
    return s;
  }

  const start = await step(30);
  assert.ok(start.hidden && start.low && !start.console.open && !start.pack && !start.paused);
  assert.deepEqual(start.field.items, {});
  assert.deepEqual(start.field.workshop.stations, []);
  if (start.smooth) assert.equal((await press('F4')).smooth, false);

  // Spend exactly the first four wood on construction.
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 4, 'C');
  await aim(-4, 0, 0);
  await press('B');
  const plan = (await press('1')).field.workshop;
  assert.equal(plan.building, 'Workbench');
  assert.match(plan.instructions, /Ready to place/);
  const built = (await press('C')).field;
  assert.deepEqual(built.items, {});
  const [bench] = built.workshop.stations;
  assert.equal(bench.kind, 'Workbench');

  // Stand away from spawn so an accidental R reset would move the player.
  await step(10, ['W']);
  const aimed = await aim(-4, 0.7, 0);
  assert.equal(aimed.field.workshop.target, bench.id);
  assert.notDeepEqual(aimed.feet, start.feet);
  assert.equal((await crafting('I', 'Stone pick')).field.crafting.station, 'Workbench');
  const reset = await crafting('R', 'Stone pick');
  assert.deepEqual(reset.feet, aimed.feet);
  assert.equal(reset.field.workshop.source, null);
  const held = await step(20, ['Shift', 'W', 'Space']);
  assert.deepEqual(held.feet, aimed.feet);
  await step(3);
  const tools = await crafting('W', 'Stone pick');
  assert.deepEqual(tools.field.crafting.visible.slice(0, 7), [
    'Stone pick', 'Stone axe', 'Stone shovel', 'Iron pick', 'Iron axe', 'Iron shovel', 'Wooden hammer',
  ]);
  await crafting('8', 'Saw planks');
  await crafting('Right', 'Press paper');
  await crafting('Left', 'Saw planks');
  assert.ok((await crafting('PageDown', 'Saw planks')).field.crafting.first > 0);
  assert.equal((await crafting('PageUp', 'Saw planks')).field.crafting.first, 0);
  const blocked = await crafting('Enter', 'Saw planks');
  assert.equal(blocked.field.message, 'Need 1 more Wood');
  assert.deepEqual(blocked.field.items, {});
  assert.deepEqual(blocked.field.workshop.stations, [bench]);
  await capture();
  // Browsing a higher tier must not silently turn a plain bench into one.
  const parts = await crafting('M', 'Bronze pipe');
  assert.equal(parts.field.crafting.station, 'Mechanical bench');
  assert.deepEqual(parts.field.crafting.visible.slice(0, 4), [
    'Bronze pipe', 'Form bronze casing', 'Cut bronze gear', 'Fit steam valve',
  ]);
  const gated = await crafting('2', 'Form bronze casing');
  assert.match(gated.field.message, /mechanical bench/i);
  assert.deepEqual(gated.field.items, {});
  await capture();
  const engineering = await crafting('G', 'Press graphite');
  assert.equal(engineering.field.crafting.station, 'Engineering bench');
  assert.deepEqual(engineering.field.items, {});

  await close();
  const free = await step(10, ['S']);
  assert.ok(free.feet[0] > aimed.feet[0] + 0.2, 'Movement still suppressed after Escape');
  await aim(1.72, 0.16, -3.3);
  const gathered = await take('Wood', 4, 'C');
  assert.match(gathered.field.message, /4 in pack/);
  assert.equal((await aim(-4, 0.7, 0)).field.workshop.target, bench.id);
  assert.equal((await crafting('I', 'Stone pick')).field.message, '');
  const made = await crafting('8', 'Saw planks');
  assert.deepEqual(made.field.items, { Wood: 3, Plank: 4 });
  await capture();
  const done = await close();
  assert.deepEqual(done.field.items, made.field.items);
  assert.equal(done.field.message, '', 'Stale gathering count after crafting');
  await capture();

  const removed = await press('K');
  assert.deepEqual(removed.field.workshop.stations, []);
  assert.deepEqual(removed.field.items, { Wood: 7, Plank: 4 });
  // A manual hearth has no routes. X must not leave it in connection mode.
  await press('R');
  await aim(-1.16, 0.18, -4.6);
  for (const n of [4,8]) await take('Stone', n, 'C');
  await aim(4, 0, 0);
  await press('B');
  await press('2');
  const [hearth] = (await press('E')).field.workshop.stations;
  assert.equal(hearth.kind, 'Hearth');
  assert.equal((await aim(4, 0.7, 0)).field.workshop.target, hearth.id);
  const manual = await press('X');
  assert.equal(manual.field.workshop.source, null);
  assert.match(manual.field.message, /manual.*No connection ports/);
  await panel('I', 'Station');
  await capture();
  await panel('3', 'Station');
  await panel('2', 'Inventory');
  await panel('3', 'Inventory');
  await panel('1', 'Station');
  const end = await close();
  assert.deepEqual(end.field.items, removed.field.items);
  console.log('Bench crafting, cost and tier gates, movement and hearth tabs passed', { frames: end.frame });
}, { layout: 0 });
