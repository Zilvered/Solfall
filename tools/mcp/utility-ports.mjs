// Synthetic late-game stock only. Use the field tool for every connection.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { checkpoint, industrial, installMachine } from './progress/industrial.mjs';
import { face, machine, place } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const shop = s => s.field.workshop;
const routes = s => shop(s).routes;

// Reference the case dimensions, independently of the renderer's port math.
// A quarter turn swaps the bender's 1.84 m width and 1.76 m depth.
function seam(route, faces, expected) {
  assert.deepEqual(route.faces, faces, route.kind);
  assert.equal(route.ports.length, 2);
  for (const [i, point] of route.ports.entries()) {
    assert.equal(point.length, 3);
    for (const [axis, value] of point.entries()) {
      assert.ok(Math.abs(value - expected[i][axis]) < 0.0001,
        route.kind + ' ' + faces[i] + ' socket at ' + point + ', expected ' + expected[i]);
    }
  }
}

await withGame(async game => {
  const { press, aim } = controls(game);
  const { capture, step } = game;
  const start = await industrial(game);
  assert.ok(start.low && start.saves.layout === 0);
  await installMachine(game, 'Workbench', -4, -2);
  const boiler = await installMachine(game, 'Boiler', -2, 4);
  const turbine = await installMachine(game, 'LV turbine', 2, 4);
  const bender = await place(game, 'LV bender', 4, 0, '0', 'F');
  const bare = await game.state();
  assert.equal(machine(bare, bender).pose[1], 1);
  assert.deepEqual(routes(bare), []);

  async function view(x, y, z) {
    await aim(x, y, z);
    await step(3);
    await capture();
  }
  // Looking between the stations keeps both facing sockets in the shot.
  await view(0, 1.39, 4);
  await view(3, 1.74, 2);

  async function preview(from, to) {
    const before = await face(game, from);
    assert.equal(shop(await press('X')).source, from);
    const s = await face(game, to);
    assert.equal(shop(s).source, from);
    assert.deepEqual(s.field.items, before.field.items);
    assert.deepEqual(routes(s), routes(before));
    return s;
  }

  async function refuse(from, to, reason) {
    const plan = await preview(from, to);
    assert.match(shop(plan).instructions, reason);
    const rejected = await press('E');
    assert.match(rejected.field.message, reason);
    assert.deepEqual(rejected.field.items, plan.field.items);
    assert.deepEqual(routes(rejected), routes(plan));
    assert.equal(shop(rejected).source, from);
    assert.equal(shop(await press('Escape')).source, null);
  }

  async function build(from, to, kind, item, point) {
    const plan = await preview(from, to);
    assert.match(shop(plan).instructions, /Ready/);
    // Aim just inside the receiving case to frame more of the ghost line.
    await view(...point);
    assert.equal(shop(await game.state()).target, to);
    const built = await press('E');
    assert.equal(shop(built).source, null, built.field.message);
    assert.equal(routes(built).length, routes(plan).length + 1, built.field.message);
    const line = routes(built).find(r => r.from === from && r.to === to && r.kind === kind);
    assert.ok(line, built.field.message);
    assert.equal(line.sections, 2);
    assert.deepEqual(built.field.items, { ...plan.field.items, [item]: plan.field.items[item] - 2 });
    return line;
  }

  await refuse(boiler, bender, /no matching .*ports/i);
  const steam = await build(boiler, turbine, 'Steam pipe', 'Bronze pipe', [1.25, 1.39, 4]);
  seam(steam, ['East', 'West'], [[-2 + 1.88 / 2, 1.39, 4], [2 - 1.86 / 2, 1.39, 4]]);
  await view(0, 1.39, 4);

  // The cable runs two metres east and four north. Both ends must seat
  // squarely on the dominant face, with neither end cutting a corner.
  const cable = await build(turbine, bender, 'LV cable', 'Tin cable', [4, 1.74, 0.75]);
  seam(cable, ['North', 'South'], [[2, 1.74, 4 - 1.84 / 2], [4, 1.74, 1.84 / 2]]);
  await view(3, 1.74, 2);

  const spareBoiler = await installMachine(game, 'Boiler', -4, 0);
  const spareBender = await place(game, 'LV bender', 0, -2, '0');
  await refuse(spareBoiler, turbine, /inlet occupied/i);
  await refuse(turbine, spareBender, /port already in use/i);

  // Remove one cable after saving, so a no-op load cannot pass the test.
  const saved = await checkpoint(game, 'F6');
  await preview(turbine, bender);
  const cut = await press('Q');
  assert.deepEqual(routes(cut), [steam]);
  assert.equal(cut.field.items['Tin cable'], saved.field.items['Tin cable'] + 2);
  const restored = await checkpoint(game, 'F9');
  assert.equal(restored.saves.restores, start.saves.restores + 1);
  assert.deepEqual(routes(restored), [steam, cable]);
  assert.deepEqual(restored.field.items, saved.field.items);
  // Step into the aisle for an unobstructed look at both elbows.
  await aim(0, 1.65, 4);
  await step(16, ['Shift', 'W']);
  await view(3, 1.74, 2);
  console.log('Steam and diagonal LV seams, incompatible services, occupied sockets and reload passed',
    game.sha256, game.cwd);
}, { layout: 0 });
