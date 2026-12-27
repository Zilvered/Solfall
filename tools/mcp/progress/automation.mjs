import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, face, machine } from './kit.mjs';

export async function automation(game) {
  const { press } = controls(game);
  const start = await game.state();
  const lab = start.field.workshop.stations.find(s => s.kind === 'Research bench');
  assert.equal(lab?.produced, 4, 'Start from samples.sav after Electrical Theory');
  const { 'Mechanical sample': red, 'Electrical sample': green, ...pack } = start.field.items;
  assert.deepEqual([red, green], [12, 12]);

  await face(game, lab.id);
  let s = await press('C');
  assert.deepEqual(s.field.items, pack);
  const wells = count => count ? { 'Mechanical sample': count, 'Electrical sample': count } : {};
  assert.deepEqual(machine(s, lab.id).input, wells(12));

  for (const [study, completed, remaining] of [
    ['Material Handling', 5, 8],
    ['Powered Extraction', 6, 4],
    ['Automated Assembly', 7, 0],
  ]) {
    const selected = () => s.field.workshop.instructions.includes(study);
    for (let i = 0; i < 7 && !selected(); i++) s = await press('Next');
    assert.ok(selected(), 'Cannot select ' + study);
    s = await press('Enter');
    assert.ok(machine(s, lab.id).status.startsWith(study), s.field.message || machine(s, lab.id).status);

    // Each study takes 60 simulated seconds. Stop as soon as the bench finishes.
    for (let i = 0; i < 12 && machine(s, lab.id).produced < completed; i++) {
      assert.ok(machine(s, lab.id).running, machine(s, lab.id).status);
      s = await game.step(300);
    }
    const done = machine(s, lab.id);
    assert.equal(done.produced, completed, done.status);
    assert.deepEqual(done.input, wells(remaining));
    console.log('Completed', study, s.frame);
  }

  assert.equal((await press('I')).console.id, lab.id);
  assert.equal((await press('4')).console.tab, 'Research');
  await game.capture();
  const order = await press('5');
  assert.equal(order.console.tab, 'Order');
  assert.doesNotMatch(machine(order, lab.id).status, /Coils/);
  const accepted = await press('Enter');
  assert.equal(accepted.console.notice, 'Start order applied');
  assert.match(machine(accepted, lab.id).status, /^Coils 0\/6/, accepted.console.notice);
  const early = await press('Enter');
  assert.equal(early.console.notice, 'Waiting for coil 1 of 6 by belt');
  await game.capture();

  const closed = await press('Escape');
  assert.ok(!closed.console.open && !closed.paused);
  assert.deepEqual(closed.field.items, pack);
  assert.match(machine(closed, lab.id).status, /^Coils 0\/6/);
  return checkpoint(game, 'automation');
}
