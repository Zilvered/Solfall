// node tools/mcp/research-desk.mjs <opening.sav>
// Uses the earned Basic Mechanics checkpoint. run() loads a private copy.
import assert from 'node:assert/strict';
import { controls, small } from './field-kit.mjs';
import { face, machine, run } from './progress/kit.mjs';

const [source, ...extra] = process.argv.slice(2);
assert.ok(source && !extra.length, 'Provide opening.sav with Basic Mechanics in progress');

async function researchDesk(game) {
  const { press } = controls(game);
  const before = await game.state();
  const bench = before.field.workshop.stations.find(s => s.kind === 'Research bench');
  assert.match(bench?.status, /Basic Mechanics/);
  const sample = 'Mechanical sample';
  assert.equal(bench.input[sample], 4);
  assert.equal(bench.produced, 0);
  const lab = s => machine(s, bench.id);
  const stock = (s, loaded) => {
    assert.equal(lab(s).input[sample] ?? 0, loaded);
    assert.equal(s.field.items[sample] ?? 0, 4 - loaded - 2 * lab(s).produced);
  };
  // The centered panel is 1160 × 730 UI units. Both 16:9 test modes have
  // the same logical size. The smaller window uses the minimum scale of 0.6.
  function point(x, y) {
    return [0.5 + (x - 580) / (small ? 800 / 0.6 : 1600),
      0.5 + (y - 365) / (small ? 500 / 0.6 : 900)];
  }
  async function click(x, y) {
    const pointer = point(x, y);
    await game.perform({ op: 'step', frames: 2, pointer, left: true });
    return game.step(3);
  }

  await face(game, bench.id);
  assert.equal((await press('I')).console.id, bench.id);
  assert.equal((await press('4')).console.tab, 'Research');
  const paused = await click(806, 579);
  assert.ok(lab(paused).paused && lab(paused).progress > 0);
  assert.equal((await click(110, 677)).console.hint, 1);
  const held = await game.step(60);
  assert.equal(lab(held).progress, lab(paused).progress);
  stock(held, 4);
  await game.capture();

  const cancelled = await click(606, 331);
  assert.match(cancelled.console.notice, /cancelled.*returned/i);
  assert.equal(lab(cancelled).progress, 0);
  stock(cancelled, 0);
  stock(await click(1052, 454), 1); // One red sample.
  stock(await click(1019, 579), 0); // Return all.
  stock(await click(593, 579), 4); // Fill both wells.
  assert.equal(lab(await click(806, 579)).paused, false);

  // Cross another card without selecting it, then double-click Start.
  await game.perform({ op: 'step', frames: 2, pointer: point(238, 333) });
  const started = await click(1022, 323);
  assert.match(lab(started).status, /Basic Mechanics/);
  const repeated = await click(1022, 323);
  assert.ok(lab(repeated).running && lab(repeated).progress > 0);
  stock(repeated, 4);
  const safe = await press('Enter');
  assert.ok(lab(safe).paused && lab(safe).progress > 0);
  stock(safe, 4);
  assert.ok(lab(await press('Enter')).running);
  await game.step(300);
  await game.capture();

  let done = await game.step(300);
  for (let i = 0; i < 4 && !lab(done).produced; i++) done = await game.step(90);
  assert.equal(lab(done).produced, 1);
  stock(done, 2);
  await click(238, 397); // Electrical Theory requires both independent branches.
  const locked = await click(1022, 323);
  assert.match(locked.console.notice, /Metalworking.*Primitive Metallurgy/);
  stock(locked, 2);
  await click(238, 333); // Primitive Metallurgy can be studied before Metalworking.
  const short = await click(1022, 323);
  assert.match(short.console.notice, /Mechanical sample.*2\/6/);
  assert.equal((await click(110, 677)).console.hint, 1);
  await game.capture();

  assert.equal((await click(763, 107)).console.tab, 'Order');
  assert.equal((await click(598, 107)).console.tab, 'Research');
  const closed = await click(1076, 42);
  assert.ok(!closed.console.open && !closed.paused);
  assert.equal(lab(closed).produced, 1);
  stock(closed, 2);
  assert.deepEqual(closed.field.items, before.field.items);
}

await run(researchDesk, source);
