// Relocate a live workshop with player controls, including a failed placement.
import assert from 'node:assert/strict';
import { controls, stockWorkshop } from './field-kit.mjs';
import { face, machine, place, takeOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const layout = 1;
if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';

await withGame(async game => {
  const { press, aim } = controls(game);
  const { capture, step } = game;
  const shop = s => s.field.workshop;
  const start = await stockWorkshop(game, layout);
  assert.ok(start.hidden && start.low);
  const bench = shop(start).stations.find(m => m.kind === 'Workbench').id;
  const hearth = await place(game, 'Hearth', -4, 2, '2');
  await face(game, hearth);
  await press('C');
  const batch = await step(340);
  assert.equal(machine(batch, hearth).output.Copper, 1);
  assert.ok(machine(batch, hearth).running);
  await capture();
  const initial = machine(batch, hearth);
  const picked = await press('M');
  assert.equal(shop(picked).moving, hearth);
  assert.equal(shop(picked).copy, null);
  await face(game, bench);
  const blocked = await press('E');
  assert.match(blocked.field.message, /occupied/i);
  assert.equal(shop(blocked).moving, hearth);
  assert.deepEqual(machine(blocked, hearth).pose, initial.pose);
  await capture();
  const cancel = await press('Escape');
  assert.ok(!cancel.paused && !shop(cancel).moving);
  assert.deepEqual(cancel.field.items, batch.field.items);
  assert.deepEqual(machine(cancel, hearth).pose, initial.pose);
  assert.ok(machine(cancel, hearth).progress > initial.progress);

  await face(game, hearth);
  await press('M');
  assert.match(shop(await press('F')).instructions, /Ready to move/);
  await capture();
  await game.perform({ op: 'step', frames: 1, pointer: [0.5, 0.5], right: true });
  const turned = await step(3);
  assert.deepEqual(machine(turned, hearth).pose, [initial.pose[0], 1]);
  assert.equal(shop(turned).building, null);
  const paused = await press('P');
  const before = machine(paused, hearth);
  assert.ok(before.paused && before.progress > 0 && before.progress < 1);
  await press('M');
  await press('1');
  const preview = await aim(4, 0, 2);
  assert.match(shop(preview).instructions, /Ready to move/);
  assert.equal(shop(preview).building, 'Hearth');
  await capture();
  // C normally loads a machine and Shift+E normally builds repeatedly.
  // Neither should trigger a purchase or duplicate a live machine here.
  assert.deepEqual(machine(await press('C'), hearth), before);
  await step(1, ['Shift', 'E']);
  const moved = await step(3);
  assert.equal(shop(moved).moving, null);
  assert.equal(shop(moved).stations.length, 2);
  assert.deepEqual(moved.field.items, batch.field.items);
  const expected = { ...before, pose: [[4, 0, 2], 1] };
  assert.deepEqual(machine(moved, hearth), expected);
  await face(game, hearth);
  await capture();

  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; s.saves.busy && i < 120; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
    assert.match(s.field.message, key === 'F6' ? /Saved Slot 1/ : /Loaded Slot 1/);
    return s;
  }
  await checkpoint('F6');
  await press('M');
  await aim(-4, 0, 2);
  const restored = await checkpoint('F9');
  assert.equal(shop(restored).moving, null);
  assert.deepEqual(machine(restored, hearth), expected);
  assert.deepEqual(restored.field.items, batch.field.items);
  await face(game, hearth);
  await press('P');
  const finished = await step(Math.ceil(300 * (1 - before.progress)) + 6);
  assert.equal(machine(finished, hearth).output.Copper, 2);
  const collected = await takeOutput(game, hearth);
  assert.equal(collected.field.items.Copper, 2);
  assert.equal(machine(collected, hearth).produced, 2);
  console.log('Live rotation, occupied tile, cancellation, paused relocation, reload and exact output passed.');
}, { layout });
