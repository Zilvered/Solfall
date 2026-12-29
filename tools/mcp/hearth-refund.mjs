// Seed only the starting materials. Every recipe and transfer uses the hearth UI.
import assert from 'node:assert/strict';
import { controls, small } from './field-kit.mjs';
import { checkpoint, industrial } from './progress/industrial.mjs';
import { face, machine, place } from './progress/kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { press } = controls(game);
  await industrial(game, { Stone: 8, Wood: 1, RawCopper: 2, Coal: 2 }, { earlyWorkshop: true });
  const id = await place(game, 'Hearth', -4, 0, '2');
  const hearth = s => machine(s, id);
  const input = [0.30, 0.13];
  const fuel = [0.84, 0.50];
  async function click(pointer) {
    await game.perform({ op: 'step', frames: 2, pointer, left: true });
    return game.step(2);
  }
  async function choose(index) {
    const menu = await click([0.52, 0.078]);
    assert.notEqual(menu.field.pack.recipeStart, null);
    if (menu.field.pack.recipeStart) await press('PageUp');
    const picked = await click([0.52, small ? 0.154 + index * 0.071 : 0.144 + index * 0.066]);
    assert.equal(picked.field.pack.recipeStart, null);
    return picked;
  }
  function refunded(s, job, items) {
    assert.equal(hearth(s).job, job, s.console.notice);
    assert.deepEqual(hearth(s).input, {});
    assert.deepEqual(hearth(s).output, {});
    assert.deepEqual(s.field.items, items);
    // Prove the player can see and use the stacks, not just the inventory totals.
    const { slots, counts } = s.field.pack;
    for (const [item, total] of Object.entries(items)) {
      const visible = slots.filter(([, name]) => name === item);
      assert.equal(visible.reduce((sum, [i]) => sum + counts[i], 0), total, item);
    }
  }

  await face(game, id);
  const opened = await press('I');
  assert.ok(opened.console.open && opened.field.hud.packVisible);
  assert.equal(hearth(await choose(7)).job, 'Char wood');
  // This single piece is an ingredient, but would also be valid copper fuel.
  assert.deepEqual(hearth(await click(input)).input, { Wood: 1 });
  refunded(await choose(0), 'Smelt copper ore', opened.field.items);

  await click(input);
  const hot = await click(fuel);
  assert.ok(hearth(hot).running);
  const busy = await choose(1);
  assert.equal(hearth(busy).job, 'Smelt copper ore');
  assert.deepEqual(busy.field.items, hot.field.items);
  assert.deepEqual(hearth(await game.step(300)).output, { Copper: 1 });
  assert.ok(hearth(await press('Space')).paused);
  await click(input);
  const loaded = await click(fuel);
  assert.deepEqual(hearth(loaded).input, { 'Copper ore': 1, Coal: 1 });
  assert.deepEqual(hearth(loaded).output, { Copper: 1 });
  const expected = { Wood: 1, 'Copper ore': 1, Coal: 1, Copper: 1 };
  refunded(await choose(1), 'Smelt tin', expected);
  console.log('Refunded stacks', await game.capture());
  await press('Escape');
  await checkpoint(game, 'F6');
  refunded(await checkpoint(game, 'F9'), 'Smelt tin', expected);
  console.log('Hearth wood, ore, unspent fuel and finished ingot survived switching and reload.');
}, { layout: 0, lowGraphics: true });
