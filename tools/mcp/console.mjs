// Fresh valley. Aim at world objects, then use only the keyboard inside the panel.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { step, capture } = game;
  const { press, aim, take } = controls(game);
  async function panel(key, row, tab = 'Station') {
    const s = await press(key);
    assert.ok(s.console.open && !s.paused && !s.pack, key);
    assert.equal(s.console.tab, tab, key);
    assert.equal(s.console.row, row, key);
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
  await panel('I', 0);
  const reset = await panel('R', 0);
  assert.deepEqual(reset.feet, aimed.feet);
  assert.equal(reset.field.workshop.source, null);
  const held = await step(20, ['Shift', 'W', 'Space']);
  assert.deepEqual(held.feet, aimed.feet);
  await step(3);
  await panel('2', 0, 'Inventory');
  await panel('3', 0, 'Routes');
  await panel('1', 0);
  await panel('PageDown', 4);
  await panel('PageUp', 0);
  // Six gathering tools and the hammer come before Saw planks.
  async function planks() {
    await panel('PageDown', 4);
    for (let row = 5; row <= 7; row++) await panel('Down', row);
  }
  await planks();
  await panel('4', 7); // Research and Order belong to the research bench only.
  await panel('5', 7);
  const blocked = await panel('Enter', 7);
  assert.equal(blocked.console.notice, 'Need 1 more Wood');
  assert.deepEqual(blocked.field.items, {});
  assert.deepEqual(blocked.field.workshop.stations, [bench]);
  await capture();

  await close();
  const free = await step(10, ['S']);
  assert.ok(free.feet[0] > aimed.feet[0] + 0.2, 'Movement still suppressed after Escape');
  await aim(1.72, 0.16, -3.3);
  const gathered = await take('Wood', 4, 'C');
  assert.match(gathered.field.message, /4 in pack/);
  assert.equal((await aim(-4, 0.7, 0)).field.workshop.target, bench.id);
  assert.equal((await panel('I', 0)).console.notice, '');
  await planks();
  const made = await panel('Enter', 7);
  assert.deepEqual(made.field.items, { Wood: 3, Plank: 4 });
  await capture();
  const done = await close();
  assert.deepEqual(done.field.items, made.field.items);
  assert.equal(done.field.message, '', 'Stale gathering count after crafting');
  await capture();

  const removed = await press('K');
  assert.deepEqual(removed.field.workshop.stations, []);
  assert.deepEqual(removed.field.items, { Wood: 7, Plank: 4 });
  console.log('Console checks passed', { frames: removed.frame, goods: removed.field.items });
}, { layout: 0 });
