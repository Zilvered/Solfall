// Synthetic LV stock for focused controls and transport checks. It is not
// evidence that a new player can earn these materials or research the tier.
import assert from 'node:assert/strict';
import { readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from '../field-kit.mjs';
import { face, machine } from './kit.mjs';

// Mirror the version-one save envelope in src/storage.rs. The blank slot
// comes from this exact executable. The game validates the new slot on F9.
function encode(blank, snapshot) {
  const header = Buffer.from(blank.subarray(0, 24));
  const payload = Buffer.from(JSON.stringify(snapshot));
  header.writeUInt32LE(payload.length, 12);
  let sum = 0xcbf29ce484222325n;
  for (const byte of Buffer.concat([header.subarray(8, 12), payload])) {
    sum = BigInt.asUintN(64, (sum ^ BigInt(byte)) * 0x100000001b3n);
  }
  header.writeBigUInt64LE(sum, 16);
  return Buffer.concat([header, payload]);
}

export async function checkpoint(game, command) {
  assert.ok(command === 'F6' || command === 'F9');
  const { press } = controls(game);
  let s = await press(command);
  for (let n = 0; s.saves.busy && n < 180; n++) s = await game.step(1);
  assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
  assert.match(s.field.message, command === 'F6' ? /Saved Slot/ : /Loaded Slot/);
  return s;
}

export async function industrial(game, extra = {}, { earlyWorkshop = false, demo = false } = {}) {
  const { press } = controls(game);
  const start = await game.step(12);
  assert.ok(start.hidden && !start.paused && !start.pack && start.saves.slot === 1);
  assert.deepEqual(start.field.items, {});
  assert.equal(start.field.workshop.stations.length, 0);
  assert.match(realpathSync(game.cwd), /[\\/]captures[\\/]mcp-[^\\/]+$/i);
  if (start.smooth) await press('F4');
  assert.equal((await press('F7')).saves.slot, 2);
  await checkpoint(game, 'F6');
  const saves = realpathSync(join(game.cwd, 'saves'));
  assert.match(saves, /[\\/]captures[\\/]mcp-[^\\/]+[\\/]saves$/i);
  const blank = readFileSync(join(saves, 'manual-2.sav'));
  assert.equal(blank.readUInt32LE(8), 1);
  assert.equal(blank.readUInt32LE(12), blank.length - 24);
  const snapshot = JSON.parse(blank.subarray(24).toString());
  const { factory } = snapshot.works;
  assert.equal(!!factory.first_plate_demo, demo, 'Choose the matching demo or full-game build');
  // Opening guide scenarios need exactly the requested stock and no earned milestones.
  if (!earlyWorkshop) {
    Object.assign(factory.progress, {
      copper_trial: true, electric_plates: demo ? 0 : 1,
      studies: ['BasicMechanics', 'Metalworking', 'PrimitiveMetallurgy',
        'ElectricalTheory', ...(demo ? [] : ['MaterialHandling', 'PoweredExtraction', 'AutomatedAssembly'])],
    });
  }
  const stock = earlyWorkshop ? extra : {
    Wood: 32, Stone: 64, Coal: 48, RawCopper: 32, RawIron: 32, Plank: 64,
    Bronze: 32, Copper: 32, Iron: 32, Steel: 32, SteelPlate: 64, Pipe: 64,
    CopperWire: 32, CopperCable: 32, TinCable: 64, Firebrick: 48, Motor: 32,
    Circuit: 32, Hull: 24, Piston: 16, Rotor: 12, DrillHead: demo ? 0 : 8, Belt: demo ? 0 : 64,
    Casing: 12, Gear: 16, Valve: 8, Paper: 8, Charcoal: 8, ...extra,
  };
  for (const [item, count] of Object.entries(stock)) {
    if (count) factory.inventory[item] = { count, marks: [] };
  }
  writeFileSync(join(saves, 'manual-1.sav'), encode(blank, snapshot), { flag: 'wx' });
  for (const slot of [3, 0, 1]) assert.equal((await press('F7')).saves.slot, slot);
  const ready = await checkpoint(game, 'F9');
  assert.equal(ready.saves.restores, 1);
  assert.equal(ready.field.items['Belt section'] ?? 0, stock.Belt ?? 0);
  return ready;
}

// Use the real picker. The first-page shortcuts avoid a full reverse lap
// for the two early plants. Check the resulting name in either path.
export async function selectMachine(game, kind) {
  const { press } = controls(game);
  assert.ok((await press('B')).field.workshop.buildMenu);
  const digit = { Boiler: '3', 'LV turbine': '9' }[kind] ?? '1';
  let s = await press(digit);
  for (let n = 0; digit === '1' && s.field.workshop.building !== kind && n < 24; n++) s = await press('Prev');
  assert.equal(s.field.workshop.building, kind);
  return s;
}

export async function installMachine(game, kind, x, z) {
  const { aim, press } = controls(game);
  await aim(x, 0, z);
  const plan = await selectMachine(game, kind);
  assert.match(plan.field.workshop.instructions, /Ready to place/);
  const built = await press('E');
  const station = built.field.workshop.stations.at(-1);
  assert.equal(station?.kind, kind, built.field.message);
  assert.deepEqual([station.pose[0][0], station.pose[0][2]], [x, z]);
  return station.id;
}

// A real selected pack stack, using the supported world loading action.
export async function storeStack(game, id, item) {
  const { press } = controls(game);
  let s = await face(game, id);
  assert.equal(machine(s, id).kind, 'Industrial storage');
  const count = s.field.items[item];
  assert.ok(count > 0 && count <= 64, 'Expected one stack of ' + item);
  const selected = () => s.field.workshop.instructions.includes(item + ' in pack');
  for (let n = 0; !selected() && n < Object.keys(s.field.items).length; n++) s = await press('Next');
  assert.ok(selected(), s.field.workshop.instructions);
  const loaded = await press('C');
  assert.equal(loaded.field.items[item] ?? 0, 0, loaded.field.message);
  return loaded;
}
