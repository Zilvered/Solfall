// Start a fresh valley. All inventory changes go through the same controls as a player.
import assert from 'node:assert/strict';
import { withGame } from './session.mjs';
import { controls } from './field-kit.mjs';

await withGame(async game => {
  const { press, aim, take } = controls(game);
  const { step, perform, capture } = game;
  const pointer = (x, y, buttons = {}) =>
    perform({ op: 'step', frames: 2, pointer: [x, y], ...buttons });
  async function chord(...keys) {
    await step(1, keys);
    return step(3);
  }
  async function checkpoint(key) {
    let state = await press(key);
    for (let i = 0; i < 120 && state.saves.busy; i++) state = await step(1);
    assert.ok(!state.saves.busy && !state.saves.recovery, state.field.message);
    return state;
  }
  const first = await step(30);
  assert.ok(first.hidden && !first.paused && !first.pack);
  if (first.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 12);
  await aim(-1.16, 0.18, -4.6);
  await take('Stone', 32);
  await press('R');
  await step(35, ['W']);
  await aim(3.12, 0.42, -6.9);
  await take('Fiber', 16);
  await press('Tab');
  await take('Stone pick', 1, '1');
  const start = await take('Hammer', 1, '2');
  const { items, wear } = start.field;
  const pack = state => {
    assert.ok(state.hidden && state.pack && !state.paused);
    assert.deepEqual(state.field.items, items);
    assert.equal(state.field.wear, wear);
    return state.field.pack;
  };
  const original = pack(start).slots;
  assert.deepEqual(original.slice(0, 2), [[0, 'Wood', false], [1, 'Fiber', false]]);

  // Center of the first two slots at both 960 × 540 and 800 × 500.
  assert.ok(pack(await pointer(0.085, 0.225, { left: true })).moving);
  await pointer(0.15, 0.225, { left: true });
  assert.deepEqual(pack(await step(2)).slots.slice(0, 2), [[0, 'Fiber', false], [1, 'Wood', false]]);
  await pointer(0.15, 0.225, { right: true });
  await step(2);
  await pointer(0.15, 0.225, { left: true });
  await pointer(0.15, 0.86, { left: true });
  assert.equal(pack(await step(2)).shortcuts[0], 'Wood');
  assert.deepEqual(pack(await press('S')).slots[1], [1, 'Wood', true]);

  // Neither a cancelled drag nor crossing a locked destination spends a unit.
  const sorted = pack(await step(2)).slots;
  await pointer(0.085, 0.225, { left: true });
  await pointer(0.15, 0.225, { left: true });
  assert.deepEqual(pack(await step(2)).slots, sorted);
  await pointer(0.085, 0.225, { left: true });
  await pointer(0.99, 0.98, { left: true });
  assert.deepEqual(pack(await step(2)).slots, sorted);
  assert.equal(pack(await press('E')).category, 'Materials');
  assert.equal(pack(await press('Q')).category, 'All');
  await press('F');
  for (const k of ['P', 'I', 'C', 'K']) await press(k);
  const search = pack(await press('Enter'));
  assert.equal(search.search, 'pick');
  assert.equal(search.selected, 'Stone pick');
  await press('Backspace');
  await press('L');
  await chord('Shift', '2');
  await press('P');
  const ready = pack(await press('A'));
  assert.ok(ready.auto);
  assert.equal(ready.pinned, 'Stone pick');
  assert.equal(ready.shortcuts[1], 'Stone pick');
  assert.ok(ready.slots.find(([, name, locked]) => name === 'Stone pick' && locked));
  await capture();

  assert.equal((await checkpoint('F6')).saves.saved, 1);
  await press('A');
  await press('P');
  await press('L');
  assert.equal((await checkpoint('F9')).saves.restores, 1);
  // Opening shortcut 2 must not also craft a hammer.
  const restored = pack(await press('2'));
  assert.equal(restored.selected, 'Stone pick');
  for (const key of ['slots', 'shortcuts', 'pinned', 'auto']) assert.deepEqual(restored[key], ready[key]);
  await capture();
  await press('Enter');
  await press('Down');
  assert.equal(pack(await press('Escape')).moving, false);
  assert.equal((await press('Escape')).pack, false);
  assert.equal(pack(await press('1')).selected, 'Wood');
  console.log('Pack passed. Totals, lock positions, tool wear, shortcuts and recipe restored.');
}, { layout: 0 });
