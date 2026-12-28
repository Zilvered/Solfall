// Continue a real five-coil order. The bench counts accepted receipts, while
// a belt's transfer count includes anything it has not delivered yet.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, face, machine } from './kit.mjs';

export async function trace(game) {
  const { press } = controls(game);
  const start = await game.state();
  const lab = start.field.workshop.stations.find(m => m.kind === 'Research bench');
  assert.ok(lab && !lab.paused, 'Expected an active research bench');
  const delivery = s => s.field.workshop.routes.find(r => r.kind === 'Belt' && r.to === lab.id);
  const belt = delivery(start);
  assert.ok(belt, 'Expected a delivery belt to the research bench');
  assert.equal(machine(start, belt.from).kind, 'LV assembler');
  const complete = 'First Shift complete';

  function check(s, count, goal) {
    const bench = machine(s, lab.id);
    assert.equal(bench.status, 'Coils ' + count + '/6 · ' + goal);
    assert.equal(s.field.objective, goal);
    const line = delivery(s);
    assert.equal(line?.from, belt.from);
    assert.equal(line.transfers, count);
    assert.deepEqual(line.cargo, []);
    const assembler = machine(s, belt.from);
    assert.equal(assembler.produced, count);
    if (count === 6) {
      assert.deepEqual(assembler.input, { 'Steel plate': 1, 'Copper wire': 1 });
      assert.deepEqual(assembler.output, {});
      const supply = s.field.workshop.routes.find(r => r.kind === 'Belt' &&
        r.to === assembler.id && machine(s, r.from).kind === 'Industrial storage');
      assert.equal(supply?.transfers, 32, 'Expected seven plates and 25 wires by belt');
      assert.deepEqual(supply.cargo, []);
    }
    assert.deepEqual(s.field.items, start.field.items);
    assert.deepEqual(bench.input, lab.input);
    assert.deepEqual(bench.output, lab.output);
  }

  async function order() {
    await press('R');
    await face(game, lab.id);
    assert.equal((await press('I')).console.id, lab.id);
    const s = await press('5');
    assert.equal(s.console.tab, 'Order');
    assert.equal(s.console.row, 0);
  }

  const pending = 'Deliver six automated coils by belt';
  check(start, 5, pending);
  await order();
  let s = await press('Enter');
  check(s, 5, pending);
  assert.equal(s.console.notice, 'Waiting for coil 6 of 6 by belt');
  await game.capture();
  const waiting = () => machine(s, lab.id).status.startsWith('Coils 5/6');
  // Allow up to three simulated minutes for a shared turbine and the final belt.
  for (let i = 0; i < 36 && waiting(); i++) s = await game.step(300);
  assert.ok(!waiting(), JSON.stringify({ assembler: machine(s, belt.from), belt: delivery(s) }));
  check(s, 6, 'Read the trace at the research bench');
  // The open panel refreshes every five factory ticks. Show all four records.
  await game.step(18);
  assert.equal((await press('PageDown')).console.row, 4);
  await game.capture();
  assert.equal((await press('PageUp')).console.row, 0);
  await game.capture();

  async function read(label, offsets) {
    // Only confirming the Order row animates the needle. Capture relative to
    // the actual press, with no keyboard input during the four-second trace.
    const first = await game.step(1, ['Enter']);
    assert.equal(first.console.notice, label + ' applied');
    check(first, 6, complete);
    let frame = 0;
    for (const offset of offsets) {
      const sample = await game.step(offset - frame);
      assert.equal(sample.frame, first.frame + offset);
      assert.equal(sample.console.tab, 'Order');
      check(sample, 6, complete);
      console.log(label, 'frame +' + offset, await game.capture());
      frame = offset;
    }
    const closed = await press('Escape');
    assert.ok(!closed.console.open && !closed.paused);
    check(closed, 6, complete);
  }

  // Baseline, first dip, rebound, second dip and settled needle at 60 Hz.
  await read('Read trace', [4, 80, 120, 180, 240]);
  const saved = await checkpoint(game, 'complete');
  let restored = await press('F9');
  for (let i = 0; restored.saves.busy && i < 120; i++) restored = await game.step(1);
  assert.ok(!restored.saves.busy && !restored.saves.recovery, restored.field.message);
  assert.equal(restored.saves.restores, saved.saves.restores + 1, restored.field.message);
  assert.match(restored.field.message, /^Loaded Slot 1/);
  check(restored, 6, complete);
  await order();
  await read('Read again', [80, 240]);
}
