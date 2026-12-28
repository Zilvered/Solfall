// The plate replay leaves the player facing the bender. run() loads a private copy.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { face, machine, run, shiftOutput } from './progress/kit.mjs';

assert.equal(process.argv.length, 3, 'Usage: node tools/mcp/mill-bender.mjs <electric.sav>');
await run(async function millBender(game) {
  const { press } = controls(game);
  const { step } = game;
  const start = await game.state();
  const { items, workshop } = start.field;
  assert.equal(items.Copper, 13);
  assert.equal(items.Steel, 4);
  assert.equal(items['Steel plate'], 1);
  const topology = s => s.field.workshop.routes.map(r => [r.from, r.to, r.kind, r.sections]);

  async function batch(kind, recipe, input, output, count, utility) {
    const initial = workshop.stations.find(m => m.kind === kind);
    assert.ok(initial, 'Missing ' + kind);
    const id = initial.id;
    const before = await face(game, id);
    const stock = before.field.items;
    const supply = s => s.field.workshop.routes.find(r => r.to === id && r.kind === utility);
    const link = supply(before);
    assert.ok(link, 'Missing ' + utility);
    assert.equal(machine(before, link.from).kind, utility === 'LV cable' ? 'LV turbine' : 'Boiler');

    async function panel(key, tab = 'Station') {
      const s = await press(key);
      assert.ok(s.console.open && !s.pack && !s.paused, key);
      assert.equal(s.console.id, id, key);
      assert.equal(s.console.tab, tab, key);
      assert.deepEqual(s.feet, before.feet, key);
      return s;
    }

    const opened = await panel('I');
    if (kind === 'LV bender') {
      // R must neither cycle the bender's only recipe nor reset the player.
      assert.equal(initial.job, recipe);
      const unchanged = await panel('R');
      assert.deepEqual(machine(unchanged, id), machine(opened, id));
      assert.deepEqual(unchanged.field.items, stock);
      assert.doesNotMatch(unchanged.console.notice, /recipe changed/i);
    }
    // Shift-click copper while the bender needs steel and the wiremill still needs tin.
    // Use the same normalized ten-column station grid as the crusher replay.
    const [slot] = opened.field.pack.slots.find(([, item]) => item === 'Copper');
    const small = process.env.SOLFALL_MCP_SMALL === '1';
    const x = small ? 0.086 + 0.062 * (slot % 10) : 0.085 + 0.0675 * (slot % 10);
    const y = small ? 0.419 + 0.070 * Math.floor(slot / 10) : 0.397 + 0.077 * Math.floor(slot / 10);
    await game.perform({ op: 'step', frames: 2, pointer: [x, y], left: true, keys: ['Shift'] });
    const rejected = await step(2);
    assert.match(rejected.console.notice, /no inlet for Copper/);
    assert.deepEqual(rejected.field.items, stock);
    assert.deepEqual(machine(rejected, id), initial);

    // Hovering a slot gives R and numbers to recipe lookup and hotbar swaps.
    await game.perform({op:'step', frames:2, pointer:[0.98,0.98]});
    if (kind === 'Steam wiremill') {
      assert.equal(initial.job, 'Draw tin');
      assert.equal(machine(await panel('R'), id).job, recipe);
    }
    const loaded = await panel('G');
    const spent = { ...stock, [input]: stock[input] - 1 };
    assert.deepEqual(loaded.field.items, spent);
    assert.deepEqual(machine(loaded, id).input, { [input]: 1 });
    const running = await step(150);
    const active = machine(running, id);
    assert.equal(active.job, recipe);
    assert.ok(active.running && active.progress > 0 && active.progress < 1, active.status);
    assert.ok(supply(running).transfers > link.transfers);
    assert.ok(machine(running, link.from).running);
    await game.capture();

    const paused = await panel('Space');
    const stopped = machine(paused, id);
    assert.ok(stopped.paused && !stopped.running);
    await panel('2', 'Inventory');
    await panel('3', 'Routes');
    await panel('1');
    const held = await step(60);
    assert.ok(held.field.ticks > paused.field.ticks);
    assert.deepEqual(machine(held, id), stopped);
    assert.equal(supply(held).transfers, supply(paused).transfers);

    await panel('Space');
    const done = await step(480);
    assert.deepEqual(machine(done, id).input, {});
    assert.deepEqual(machine(done, id).output, { [output]: count });
    assert.equal(machine(done, id).produced, initial.produced + count);
    assert.deepEqual(done.field.items, spent);
    const collected = await shiftOutput(game);
    assert.deepEqual(collected.field.items, { ...spent, [output]: (stock[output] ?? 0) + count });
    assert.deepEqual(machine(collected, id).output, {});
    const closed = await press('Escape');
    assert.ok(!closed.console.open && !closed.pack && !closed.paused);
    assert.deepEqual(topology(closed), topology(start));
    console.log(kind, id, 'used', utility, 'and collected', count, output, 'at frame', closed.frame);
  }

  await batch('LV bender', 'Press plate', 'Steel', 'Steel plate', 1, 'LV cable');
  await press('R');
  await batch('Steam wiremill', 'Draw copper', 'Copper', 'Copper wire', 2, 'Steam pipe');
}, process.argv[2]);
