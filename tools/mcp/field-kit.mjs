// Temporary development helper. Replay from a fresh valley with player controls only.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { withGame } from './session.mjs';

// Match the driver's window precedence. A station panel changes the grid's
// vertical position, so this helper targets the standalone pack only.
export const small = process.env.SOLFALL_MCP_SMALL === '1' && process.env.SOLFALL_MCP_720 !== '1';
export function packSlot(n) {
  assert.ok(Number.isInteger(n) && n >= 0 && n < 50, 'Expected a visible pack slot');
  return [0.085 + (n % 10) * (small ? 0.063 : 0.0675), 0.235 + Math.floor(n / 10) * 0.11];
}

// Near seams in src/valley/layout.rs. The optional approach X skirts a resin tree.
const routes = [
  { Coal: [-15, -22], 'Iron ore': [6, -14], 'Tin ore': [-3, -21] },
  { Coal: [-5, -14, -3.2], 'Iron ore': [-10, -16], 'Tin ore': [1, -24] },
  { Coal: [-7, -24], 'Iron ore': [6, -12], 'Tin ore': [-12, -18] },
];

export function controls({ step, state }) {
  async function press(key) {
    await step(1, [key]);
    return step(3);
  }
  async function aim(x, y, z) {
    const s = await state();
    const [a, b, c] = s.feet;
    const yaw = Math.atan2(a - x, c - z) * 180 / Math.PI;
    const pitch = Math.atan2(y - b - 1.65, Math.hypot(x - a, z - c)) * 180 / Math.PI;
    // Two frames at 0.12 degrees per pixel, with smoothing off.
    return step(2, [], [((s.yaw - yaw + 540) % 360 - 180) / 0.24, (s.pitch - pitch) / 0.24]);
  }
  async function trip(x, z, approach = x) {
    const start = await press('R');
    // Sprint at 8 m/s on the fixed 60 Hz test clock. Stop four metres short.
    // Pass the north face of the starter bench before turning west.
    const detour = approach < -2 && start.field.workshop.stations.some(m =>
      m.kind === 'Workbench' && m.pose[0][0] === -4 && m.pose[0][2] === 0) ? 15 : 0;
    if (detour) await step(detour, ['Shift', 'W']);
    await step(Math.round(Math.abs(approach) * 7.5), ['Shift', approach < 0 ? 'A' : 'D']);
    await step(Math.round((-z - 4) * 7.5) - detour, ['Shift', 'W']);
    return aim(x, 0.68, z);
  }
  async function take(item, count, key = 'G') {
    const s = await press(key);
    assert.equal(s.field.items[item], count, `Expected ${count} ${item} at ${s.feet}. ${s.field.message}`);
    return s;
  }
  return { press, aim, trip, take };
}

// From a closed menu with raw mouse input. Keep the paid bench for later jobs.
export async function starterBench(game) {
  const { press, aim } = controls(game);
  const start = await press('R');
  assert.ok(!start.smooth && start.field.items.Wood >= 4);
  await aim(-4, 0, 0);
  await press('B');
  assert.equal((await press('1')).field.workshop.building, 'Workbench');
  const built = await press('E');
  assert.equal(built.field.workshop.stations.length, start.field.workshop.stations.length + 1,
    built.field.message);
  const bench = built.field.workshop.stations.at(-1);
  assert.equal(bench.kind, 'Workbench');
  assert.deepEqual(bench.pose[0], [-4, 0, 0]);
  assert.equal(built.field.items.Wood ?? 0, start.field.items.Wood - 4);
  assert.equal((await aim(-4, 0.7, 0)).field.workshop.target, bench.id);
  return bench.id;
}

export async function starterTools(game) {
  const { press, take } = controls(game);
  const bench = await starterBench(game);
  await press('V');
  await press('W');
  await take('Stone pick', 1, '1');
  await press('Escape');
  return bench;
}

async function start(game, layout, batch, spares = batch, gather) {
  const { press, aim, take } = controls(game);
  const s = await game.step(30);
  assert.equal(s.frame, 30, 'Start the field kit in a fresh game');
  assert.ok(s.hidden && s.field && !s.pack && !s.paused);
  assert.deepEqual(s.field.items, {});
  if (s.smooth) assert.equal((await press('F4')).smooth, false);
  const offset = (layout - 1) * 0.48;
  for (const [name, count, x, y, z] of [
    ['Wood', 12, 2.2, 0.16, -3.3], ['Stone', 32, -0.68, 0.18, -4.6],
    ['Fiber', 16, 3.6, 0.42, -6.9],
  ]) {
    if (name === 'Fiber') {
      await press('R');
      await game.step(35, ['W']);
    }
    const aimed = await aim(x + offset, y, z);
    if (gather) {
      await gather(game, aimed, name, count);
    } else if (batch && s.field.quick_gather) {
      await take(name, count);
    } else {
      const total = batch ? count : name === 'Wood' ? 8 : 4;
      for (let n = 4; n <= total; n += 4) await take(name, n, 'C');
    }
  }
  await starterTools(game);
  if (spares) {
    await press('V');
    await press('W');
    await take('Hammer', 1, '7');
    await take('Stone pick', 2, '1');
    await press('Escape');
  }
  return s.copper;
}

// Mine enough for the first steam bill in whole four-unit strikes.
export async function stockOpening(game, layout) {
  const { press, trip, take } = controls(game);
  const copper = await start(game, layout, true, false);
  const seams = { 'Copper ore': copper, ...routes[layout] };
  for (const [item, count] of [['Copper ore', 16], ['Tin ore', 4], ['Iron ore', 4], ['Coal', 8]]) {
    await trip(...seams[item]);
    for (let n = 4; n <= count; n += 4) {
      const strike = await take(item, n, 'C');
      assert.equal(strike.field.sound, item.split(' ')[0]);
    }
  }
  return press('R');
}

// Leaves the live game at the terrace with the pack closed for follow-on tests.
export async function stockWorkshop(game, layout, gather) {
  assert.ok(Number.isInteger(layout) && routes[layout], 'Expected valley layout 0, 1 or 2');
  const { press, trip, take } = controls(game);
  const copper = await start(game, layout, true, true, gather);
  for (const [item, route] of Object.entries({ 'Copper ore': copper, ...routes[layout] })) {
    const aimed = await trip(...route);
    if (gather) await gather(game, aimed, item, 64, 'Stone pick');
    else await take(item, 64);
  }
  const s = await press('R');
  assert.deepEqual(s.field.items, {
    Wood: 2, Stone: 26, Fiber: 13, Hammer: 1, 'Stone pick': 2,
    'Copper ore': 64, Coal: 64, 'Iron ore': 64, 'Tin ore': 64,
  });
  const wear = s.field.quick_gather ? 256 : 64;
  assert.equal(s.field.wear, wear);
  assert.equal(s.field.hud.slots[s.field.pack.equipped].uses, 384 - wear);
  assert.deepEqual(s.feet, [0, 0, 0]);
  assert.equal(s.grounded, true);
  assert.equal(s.smooth, false);
  assert.ok(!s.pack && !s.paused);
  return s;
}

// The terrace no longer contains thousands of units in a single seam.
// Arrive facing copper after the first 64 units, then share the remaining
// wear across three surface sites. The last coal strike must break the pick.
export async function finishPick(game) {
  const { trip, take } = controls(game);
  await take('Copper ore', 128);
  await trip(...routes[0]['Iron ore']);
  await take('Iron ore', 64);
  await take('Iron ore', 128);
  await trip(...routes[0].Coal);
  await take('Coal', 64);
  return take('Coal', 128);
}

async function recover(game) {
  const { press, trip, take } = controls(game);
  const copper = await start(game, 0, false);
  await trip(...copper);
  await take('Copper ore', 64);
  const broken = await finishPick(game);
  assert.ok(!broken.field.items['Stone pick']);
  assert.deepEqual((await press('C')).field.items, broken.field.items);
  await trip(-23, -18);
  await game.capture();
  assert.equal((await press('G')).field.items.Stone, 1);
  const chipped = await game.step(26, ['C']);
  assert.equal(chipped.field.items.Stone, 3);
  assert.equal(chipped.field.wear, 0);
  await game.step(3);
  await press('R');
  await controls(game).aim(-4, 0.7, 0);
  await press('V');
  await press('W');
  await take('Stone pick', 1, '1');
  await press('Escape');
  await trip(-23, -18);
  assert.equal((await take('Stone', 4, 'C')).field.wear, 1);
  await trip(...copper);
  // Empty the remaining copper, coal and tin. The second copper site
  // supplies one more seam before the replacement breaks on the outcrop.
  await take('Copper ore', 160);
  await trip(...routes[0].Coal);
  await take('Coal', 160);
  await trip(...routes[0]['Tin ore']);
  await take('Tin ore', 64);
  await trip(-32, -34);
  for (const total of [224, 288, 320]) await take('Copper ore', total);
  await trip(-23, -18);
  // One normal swing and 352 private units leave only 31 uses.
  assert.equal((await take('Stone', 68)).field.wear, 353);
  await take('Stone', 99);
  const s = await game.state();
  assert.ok(!s.field.items['Stone pick']);
  assert.equal(s.field.wear, 0);
  return s;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2).filter(arg => arg !== '--default-graphics');
  if (args.length !== 1 || !['0', '1', '2', 'recovery'].includes(args[0])) {
    throw new Error('Usage: node tools/mcp/field-kit.mjs 0|1|2|recovery [--default-graphics]');
  }
  const recovery = args[0] === 'recovery';
  const layout = recovery ? 0 : Number(args[0]);
  await withGame(async game => {
    const s = recovery ? await recover(game) : await stockWorkshop(game, layout);
    if (!recovery) await controls(game).press('Tab');
    await game.capture();
    const result = { sha256: game.sha256, layout, recovery, frame: s.frame, field: s.field };
    writeFileSync(join(game.cwd, 'field-kit.json'), JSON.stringify(result, null, 2));
    console.log('Field kit passed', args[0], s.field.items);
  }, { layout });
}
