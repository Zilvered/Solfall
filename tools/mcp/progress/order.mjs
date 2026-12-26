import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { face, machine } from './kit.mjs';

// The first research job keeps running while the player inspects a locked order.
export async function lockedOrder(game) {
  const { press } = controls(game);
  const before = await game.state();
  const bench = before.field.workshop.stations.find(s => s.kind === 'Research bench');
  assert.ok(bench, 'Expected a research bench');
  assert.match(bench.status, /Basic Mechanics/);
  assert.equal(bench.produced, 0);
  const samples = bench.input['Mechanical sample'];
  assert.ok(samples >= 2);
  await face(game, bench.id);
  assert.equal((await press('F')).console.id, bench.id);

  async function inspect(key, row = 0, hint = 0) {
    const s = await press(key);
    assert.ok(s.console.open && s.console.tab === 'Order');
    assert.equal(s.console.row, row);
    assert.equal(s.console.hint, hint);
    assert.deepEqual(s.field.items, before.field.items);
    assert.deepEqual(s.site, before.site, 'Hint or order keys changed construction mode');
    return s;
  }
  await inspect('5');
  const locked = await inspect('Enter');
  assert.equal(locked.console.notice, 'Requires Automated Assembly');
  await game.capture();
  await inspect('H', 0, 1);
  await inspect('H', 0, 2);
  await game.capture();
  await inspect('H');
  await inspect('Down', 1);
  await inspect('H', 1, 1);
  await inspect('H', 1);
  await inspect('PageDown', 4);
  await inspect('PageUp');

  // The same H and 5 keys outside the panel should preview a door.
  assert.equal((await press('Escape')).console.open, false);
  await press('H');
  assert.match((await press('5')).site.instructions, /Roll-up door/);
  assert.deepEqual((await press('Escape')).site, before.site);
  assert.equal((await press('F')).console.id, bench.id);
  let s = await inspect('5');
  // At 60 Hz even a newly started Basic Mechanics study takes at most 900 frames.
  for (let i = 0; i < 10 && !machine(s, bench.id).produced; i++) s = await game.step(90);
  const finished = machine(s, bench.id);
  assert.equal(finished.produced, 1, finished.status);
  assert.equal(finished.input['Mechanical sample'] ?? 0, samples - 2);
  assert.equal((await inspect('Enter')).console.notice, locked.console.notice);
  assert.equal((await press('4')).console.tab, 'Research');
  await game.capture();
  const closed = await press('Escape');
  assert.ok(!closed.console.open && !closed.paused);
  assert.deepEqual(closed.field.items, before.field.items);
}
