// Run both ingredient belts and the delivery belt. Only the wiremill and the
// plate crate receive stock from the pack. Leave the sixth receipt for trace.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, connect, face, feed, machine, place } from './kit.mjs';

export async function coils(game) {
  const { press } = controls(game);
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

  await face(game, hearth);
  const cleared = await press('Q');
  assert.ok(!cleared.field.workshop.stations.some(m => m.id === hearth), cleared.field.message);
  const assembler = await place(game, 'LV assembler', -2, -4, '9', 'Next', 'Next', 'Next');
  const crate = await place(game, 'Storage crate', -4, -4, '9', 'Next', 'Next', 'Next', 'Next', 'Next');

  // Use the north aisle before the wire belt crosses it.
  await press('R');
  await game.step(44, ['W']);
  const power = await connect(game, turbine, assembler, 'LV cable', () => press('R'));
  assert.equal(power.sections, 3);
  let s = await face(game, crate);
  assert.equal(machine(s, assembler).job, 'Instrument coil');
  const plates = () => s.field.workshop.instructions.includes('Steel plate in pack');
  for (let i = 0; i < Object.keys(s.field.items).length && !plates(); i++) s = await press('Next');
  assert.ok(plates(), 'Cannot select steel plates');
  s = await press('E');
  assert.deepEqual(machine(s, crate).output, { 'Steel plate': 8 }, s.field.message);

  assert.equal((await connect(game, mill, assembler, 'Belt')).sections, 2);
  assert.equal((await connect(game, crate, assembler, 'Belt')).sections, 1);
  assert.equal((await connect(game, assembler, lab, 'Belt')).sections, 4);
  const loaded = await feed(game, mill, 'Draw copper');
  assert.equal(machine(loaded, mill).input.Copper, 12, loaded.field.message);
  assert.equal(loaded.field.items.Copper ?? 0, 0);
  assert.equal(loaded.field.items['Steel plate'] ?? 0, 0);

  function delivered(state, from, to) {
    const belt = state.field.workshop.routes.find(r => r.from === from && r.to === to);
    return belt.transfers - belt.cargo.length;
  }

  // The boiler alternates ten-second turns between the mill and the turbine.
  // Sample faster than a single coil cycle so every receipt is observed.
  s = await face(game, assembler);
  let powered = false;
  let count = 0;
  while (count < 5) {
    assert.ok(s.frame < loaded.frame + 240 * 60, JSON.stringify({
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
  assert.equal(delivered(s, crate, assembler), 8);
  assert.ok(delivered(s, mill, assembler) >= 20);
  assert.deepEqual(s.field.items, loaded.field.items);
  await face(game, lab);
  const saved = await checkpoint(game, 'five');
  assert.match(machine(saved, lab).status, /^Coils 5\/6/);
  assert.equal(delivered(saved, assembler, lab), 5);
  // Keep at least three seconds of assembly plus belt travel after F9.
  assert.equal(machine(saved, assembler).produced, 5);
  assert.ok(machine(saved, assembler).progress <= 0.7);
  await game.capture();
}
