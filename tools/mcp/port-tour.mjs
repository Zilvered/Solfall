// Fund the materials and studies only. Every hookup, movement and shipment
// below uses the normal player controls and the game's own production clock.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { industrial, installMachine, selectMachine, storeStack } from './progress/industrial.mjs';
import { connect, face, machine, place } from './progress/kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { aim, press } = controls(game);
  const { step, capture } = game;
  const start = await industrial(game, { Steel: 2, SteelPlate: 6, Pail: 1, Water: 1 });
  assert.ok(start.hidden && start.low);
  await place(game, 'Workbench', 0, 4, '1');
  const boiler = await place(game, 'Boiler', 4, -2, '3');
  await face(game, boiler);
  const fired = await press('C');
  assert.equal(fired.field.items['Water (L)'] ?? 0, 0, fired.field.message);
  const turbine = await place(game, 'LV turbine', -2, -2, '9');
  const stock = await installMachine(game, 'Industrial storage', -4, 2);
  const bin = await installMachine(game, 'Industrial storage', 4, 2);
  // Quarter-turn the press so the belts meet its open roller ramps.
  const pressId = await place(game, 'LV bender', 0, 2, '0', 'F');
  assert.equal(machine(await game.state(), pressId).pose[1], 1);
  await connect(game, boiler, turbine, 'Steam pipe');
  const cable = await connect(game, turbine, pressId, 'LV cable');
  assert.deepEqual(cable.faces, ['South', 'North']);
  for (const [from, to] of [[stock, pressId], [pressId, bin]]) {
    assert.equal((await connect(game, from, to, 'Belt')).sections, 2);
  }

  async function view(x, y, z) {
    await aim(x, y, z);
    return step(3);
  }
  async function shot(label) {
    console.log(label, await capture());
  }
  async function sidestep(sign) {
    await press('R');
    await step(15, ['Shift', sign < 0 ? 'A' : 'D']);
    return view(sign * 1.83, 0.89, 2);
  }
  async function parcel(s, from, item, fraction) {
    const belt = state => state.field.workshop.routes.find(r => r.from === from && r.kind === 'Belt');
    // Allow one dispatch interval, sampling often enough to catch a short span.
    for (let i = 0; !belt(s).cargo.length && i < 16; i++) s = await step(9);
    const cargo = belt(s).cargo[0];
    assert.equal(cargo?.item, item, JSON.stringify(belt(s)));
    const at = cargo.dispatched + Math.round((cargo.arrival - cargo.dispatched) * fraction);
    // Three virtual input frames per simulation tick.
    if (at > s.field.ticks) s = await step(3 * (at - s.field.ticks));
    assert.equal(belt(s).cargo[0]?.item, item);
    return s;
  }

  await view(0, 1.20, 2);
  await shot('Quarter-turned bender and LV socket');
  await storeStack(game, stock, 'Steel');
  let s = await parcel(await sidestep(-1), stock, 'Steel', 0.86);
  await shot('Steel approaching the inlet roller');
  // Keep the first plate in view even if the boiler is still warming.
  for (let i = 0; !machine(s, pressId).running && i < 25; i++) s = await step(300);
  assert.ok(machine(s, pressId).running, machine(s, pressId).status);
  assert.ok(machine(s, turbine).running);
  s = await sidestep(1);
  const remaining = Math.ceil((1 - machine(s, pressId).progress) * 600);
  if (remaining > 0) s = await step(remaining);
  await parcel(s, pressId, 'Steel plate', 0.14);
  await shot('Pressed plate leaving the outlet ramp');
  await step(72);
  assert.deepEqual(machine(await game.state(), bin).output, { 'Steel plate': 1 });

  // The east aisle reaches the shore without crossing a conveyor.
  await press('R');
  await step(90, ['Shift', 'D']);
  await aim(16, -0.47, 0);
  await selectMachine(game, 'Shore intake');
  const wet = await press('E');
  const pump = wet.field.workshop.stations.at(-1);
  assert.equal(pump.kind, 'Shore intake', wet.field.message);
  const water = await connect(game, pump.id, boiler, 'Water pipe', () => press('R'));
  assert.deepEqual(water.faces, ['West', 'East']);
  await press('R');
  await step(90, ['Shift', 'D']);
  await step(16, ['Shift', 'S']);
  s = await view(...water.ports[0]);
  assert.match(machine(s, pump.id).status, /Supplying 1 L/);
  await shot('River pump outlet and water pipe');
  console.log('Port tour passed', game.sha256, game.cwd);
}, { layout: 0, lowGraphics: true });
