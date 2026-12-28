// Draw wire in a hand-fed steam machine. Carry it and the plates to one
// industrial inlet, then automate both assembler ingredients and receipts.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { installMachine, storeStack } from './industrial.mjs';
import { checkpoint, collect, connect, face, feed, machine, place } from './kit.mjs';

export async function coils(game) {
  const { aim, press } = controls(game);
  const start = await press('R');
  const station = kind => start.field.workshop.stations.find(m => m.kind === kind).id;
  const lab = station('Research bench');
  const mill = station('Steam wiremill');
  const turbine = station('LV turbine');
  const hearth = station('Hearth');
  assert.equal(machine(start, lab).produced, 7, 'Start from extraction.sav');
  assert.match(machine(start, lab).status, /^Coils 0\/6/);
  assert.equal(start.field.items.Copper, 12);
  assert.equal(start.field.items['Steel plate'], 8);

  const loaded = await feed(game, mill, 'Draw copper');
  assert.equal(machine(loaded, mill).input.Copper, 12, loaded.field.message);
  const drawn = await collect(game, mill, 'Copper wire', 24);
  assert.equal(drawn.field.items['Copper wire'], 25);

  // Clear the hearth before the relocated lab hides it from view.
  await face(game, hearth);
  const cleared = await press('K');
  assert.ok(!cleared.field.workshop.stations.some(m => m.id === hearth), cleared.field.message);

  // Move the bench to the west of the protected reset position. The
  // delivery belt can then run straight down that aisle on its own face.
  await face(game, lab);
  assert.equal((await press('M')).field.workshop.moving, lab);
  await aim(-2, 0, 2);
  assert.deepEqual(machine(await press('E'), lab).pose[0], [-2, 0, 2]);
  const assembler = await place(game, 'LV assembler', -2, -4, '9', 'Next', 'Next', 'Next');
  const crate = await installMachine(game, 'Industrial storage', -4, -4);
  await press('R');
  await game.step(44, ['W']);
  const power = await connect(game, turbine, assembler, 'LV cable', () => press('R'));
  assert.equal(power.sections, 3);
  await storeStack(game, crate, 'Steel plate');
  const stored = await storeStack(game, crate, 'Copper wire');
  assert.equal(machine(stored, assembler).job, 'Instrument coil');
  assert.deepEqual(machine(stored, crate).output, { 'Steel plate': 7, 'Copper wire': 25 });
  assert.equal((await connect(game, assembler, lab, 'Belt')).sections, 3);
  assert.equal((await connect(game, crate, assembler, 'Belt')).sections, 1);

  function delivered(state, from, to) {
    const belt = state.field.workshop.routes.find(r => r.from === from && r.to === to);
    return belt.transfers - belt.cargo.length;
  }

  // Sample faster than a single coil cycle so every receipt is observed.
  let s = await face(game, assembler);
  const running = s;
  let powered = false;
  let count = 0;
  while (count < 5) {
    assert.ok(s.frame < running.frame + 150 * 60, JSON.stringify({
      mill: machine(s, mill), assembler: machine(s, assembler), lab: machine(s, lab),
    }));
    s = await game.step(count === 4 ? 120 : 300);
    const made = machine(s, assembler);
    // Capture mid-cycle so the throttled field HUD has refreshed since handoff.
    if (!powered && made.running && made.progress >= 0.2 && made.progress <= 0.8) {
      assert.match(machine(s, turbine).status, /Supplying 32 LV/);
      await game.capture();
      powered = true;
    }
    const received = delivered(s, assembler, lab);
    assert.ok(received === count || received === count + 1);
    assert.ok(machine(s, lab).status.startsWith('Coils ' + received + '/6'));
    if (received > count) console.log('Coil received', received, s.frame);
    count = received;
  }

  assert.ok(powered, 'Never observed the assembler under load');
  assert.equal(delivered(s, crate, assembler), 32);
  assert.deepEqual(machine(s, crate).output, {});
  assert.deepEqual(s.field.items, running.field.items);
  await face(game, lab);
  const saved = await checkpoint(game, 'five');
  assert.match(machine(saved, lab).status, /^Coils 5\/6/);
  assert.equal(delivered(saved, assembler, lab), 5);
  // Keep at least three seconds of assembly plus belt travel after F9.
  assert.equal(machine(saved, assembler).produced, 5);
  assert.ok(machine(saved, assembler).progress <= 0.7);
  await game.capture();
}
