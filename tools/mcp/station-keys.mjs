// Start empty. Deliberately leave the pointer over real stacks during station shortcuts.
import assert from 'node:assert/strict';
import { controls, packSlot } from './field-kit.mjs';
import { face, machine, place } from './progress/kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
if (process.argv.includes('--720')) process.env.SOLFALL_MCP_720 = '1';
const small = process.env.SOLFALL_MCP_SMALL === '1' && process.env.SOLFALL_MCP_720 !== '1';
const row = i => small ? [0.085 + i * 0.063, 0.418] : [0.085 + i * 0.066, 0.399];

await withGame(async game => {
  const { press, aim, take } = controls(game);
  const hover = pointer => game.perform({ op: 'step', frames: 3, pointer });
  async function assign(digit) {
    await game.step(1, ['Shift', digit]);
    return game.step(3);
  }

  const start = await game.step(30);
  assert.ok(start.hidden && start.low && !start.pack && !start.paused);
  if (start.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  for (const n of [4, 8, 12]) await take('Wood', n, 'C');
  await aim(-1.16, 0.18, -4.6);
  for (const n of [4, 8, 12, 16]) await take('Stone', n, 'C');
  await press('R');
  await game.step(35, ['W']);
  await aim(3.12, 0.42, -6.9);
  await take('Fiber', 4, 'C');
  await press('R');
  await press('B');
  assert.equal((await assign('2')).field.hud.slots[1].build, 'Workbench');
  await press('Escape');
  await place(game, 'Workbench', -4, 0, '1');
  const hearth = await place(game, 'Hearth', 4, 0, '2');
  await face(game, hearth);
  assert.equal((await press('I')).console.tab, 'Station');
  const before = await hover(row(2));
  const { items, pack, hud } = before.field;
  assert.deepEqual(pack.slots.map(([i]) => i), [0, 1, 2]);
  assert.equal(hud.slots[1].build, 'Workbench');
  assert.equal(machine(before, hearth).job, 'Smelt copper ore');
  console.log('Station footer', await game.capture());

  function unchanged(s) {
    assert.deepEqual(s.field.items, items);
    assert.deepEqual(s.field.pack.slots, pack.slots);
    assert.deepEqual(s.field.pack.counts, pack.counts);
    assert.deepEqual(s.field.hud.slots, hud.slots);
    assert.ok(!s.field.pack.book && !s.field.pack.moving);
  }
  const inventory = await press('2');
  assert.equal(inventory.console.tab, 'Inventory');
  unchanged(inventory);
  assert.equal((await press('1')).console.tab, 'Station');
  await hover(row(2));
  const recipe = await press('R');
  assert.equal(recipe.console.tab, 'Station');
  assert.equal(machine(recipe, hearth).job, 'Smelt tin');
  unchanged(recipe);

  function moved(s, from, to) {
    assert.deepEqual(s.field.items, items);
    assert.equal(s.field.pack.counts[from], 0);
    assert.equal(s.field.hud.slots[to].item, pack.slots[from][1]);
    assert.equal(s.field.hud.slots[to].count, pack.counts[from]);
    assert.ok(!s.field.hud.slots[to].build && !s.field.pack.moving);
  }
  const hovered = await assign('2');
  assert.equal(hovered.console.tab, 'Station');
  moved(hovered, 2, 1);

  // Keep the pointer over slot zero while the keyboard selects slot one.
  const parked = await hover(row(0));
  const cursor = parked.field.pack.cursor;
  if (cursor === 1) await press('Left');
  const selected = await press(cursor > 1 ? 'Left' : 'Right');
  assert.equal(selected.field.pack.cursor, 1);
  assert.equal(selected.field.pack.selected, pack.slots[1][1]);
  const keyboard = await assign('3');
  assert.equal(keyboard.console.tab, 'Station');
  moved(keyboard, 1, 2);
  assert.equal(keyboard.field.pack.counts[0], pack.counts[0]);
  assert.ok(!(await press('Escape')).console.open);

  assert.ok((await press('Tab')).pack);
  await hover(packSlot(0));
  const ordinary = await press('4');
  assert.ok(ordinary.pack);
  moved(ordinary, 0, 3);
  moved(ordinary, 1, 2);
  moved(ordinary, 2, 1);
  console.log('Station tab, recipe and deliberate hotbar assignments passed', game.sha256, game.cwd);
}, { layout: 0, lowGraphics: true });
