// Use the slot written by steam.mjs. Never load a player's profile or edit a save.
import assert from 'node:assert/strict';
import { constants, copyFileSync, mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { machine, shiftOutput, takeOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const source = process.env.SOLFALL_CRUSHER_SAVE;
const usage = 'Set SOLFALL_CRUSHER_SAVE to captures/mcp-*/saves/manual-1.sav from steam.mjs';
assert.ok(source, usage);
const fixture = realpathSync(source);
assert.match(fixture, /[\\/]captures[\\/]mcp-[^\\/]+[\\/]saves[\\/]manual-1\.sav$/i, usage);

await withGame(async game => {
  const { step, capture, cwd, sha256 } = game;
  const { press } = controls(game);
  const fresh = await step(30);
  assert.ok(fresh.hidden && fresh.low && !fresh.paused && !fresh.pack);
  assert.equal(fresh.saves.slot, 1);
  assert.deepEqual(fresh.field.workshop.stations, []);
  const saves = join(cwd, 'saves');
  mkdirSync(saves, { recursive: true });
  copyFileSync(fixture, join(saves, 'manual-1.sav'), constants.COPYFILE_EXCL);
  let restored = await press('F9');
  for (let i = 0; i < 120 && restored.saves.busy; i++) restored = await step(1);
  assert.ok(!restored.saves.busy && !restored.saves.recovery, restored.field.message);
  assert.equal(restored.saves.restores, 1, restored.field.message);

  // The saved camera faces the crusher. Clear the existing output and cancel queued work.
  const ready = await step(2);
  const { target, routes } = ready.field.workshop;
  const crusher = s => machine(s, target);
  const initial = crusher(ready);
  assert.ok(ready.field.hud.visible && !ready.field.hud.packVisible);
  assert.equal(initial.kind, 'Steam crusher');
  assert.equal(initial.job, 'Crush copper');
  assert.deepEqual(initial.input, { 'Copper ore': 51 });
  assert.deepEqual(initial.output, { 'Crushed copper': 2 });
  assert.ok(routes.some(r => r.kind === 'Steam pipe' && r.to === target));
  if (process.argv.includes('--full-output')) {
    // Let the real connected line fill the 64-unit buffer without collecting.
    let s = await press('I');
    for (let batch = 0; batch < 33 && crusher(s).status !== 'Output full'; batch++) {
      s = await step(600);
    }
    const blocked = crusher(s);
    assert.equal(blocked.status, 'Output full');
    assert.deepEqual(blocked.output, { 'Crushed copper': 64 });
    assert.deepEqual(blocked.input, { 'Copper ore': 20 });
    await capture();
    assert.deepEqual(crusher(await step(600)), blocked);
    const emptied = await shiftOutput(game);
    assert.equal(emptied.field.items['Crushed copper'], (ready.field.items['Crushed copper'] ?? 0) + 64);
    assert.deepEqual(crusher(emptied).output, {});
    const restarted = await step(100);
    assert.ok(crusher(restarted).running && crusher(restarted).progress > 0);
    writeFileSync(join(cwd, 'blocked.json'), JSON.stringify({ sha256, blocked: s, emptied, restarted }, null, 2));
    console.log('Full buffer stopped the crusher. Collecting 64 units restarted it.');
    return;
  }
  await takeOutput(game, target);
  const clean = await press('U');
  const stock = { ...ready.field.items };
  for (const [item, amount] of Object.entries({ ...initial.input, ...initial.output })) {
    stock[item] = (stock[item] ?? 0) + amount;
  }
  assert.deepEqual(clean.field.items, stock);
  assert.deepEqual(crusher(clean).input, {});
  assert.deepEqual(crusher(clean).output, {});
  assert.equal(crusher(clean).progress, 0);

  async function panel(key, tab = 'Station') {
    const s = await press(key);
    assert.ok(s.hidden && s.console.open && !s.paused && !s.pack, key);
    assert.equal(s.console.id, target, key);
    assert.equal(s.console.tab, tab, key);
    assert.ok(!s.field.hud.visible, key);
    assert.equal(s.field.hud.packVisible, tab === 'Station', key);
    assert.deepEqual(s.feet, ready.feet, key);
    return s;
  }

  const opened = await panel('I');
  const loaded = await panel('G');
  const spent = { ...stock, 'Copper ore': stock['Copper ore'] - 1 };
  assert.deepEqual(loaded.field.items, spent);
  assert.deepEqual(crusher(loaded).input, { 'Copper ore': 1 });
  const running = await step(150);
  assert.ok(crusher(running).running && crusher(running).progress > crusher(loaded).progress);
  await capture();
  const rejected = await panel('R');
  assert.match(rejected.console.notice, /finish the batch/i);
  assert.equal(crusher(rejected).job, initial.job);
  assert.deepEqual(rejected.field.items, spent);
  const paused = await panel('Space');
  const stalled = crusher(paused);
  assert.ok(stalled.paused && !stalled.running && stalled.progress > 0 && stalled.progress < 1);
  const held = await step(90);
  assert.ok(held.field.ticks > paused.field.ticks);
  assert.deepEqual(crusher(held), stalled);
  await capture();

  await step(1,['Ctrl','F']);
  await step(2);
  await panel('W');
  const filtered = await panel('Enter');
  assert.equal(filtered.field.pack.search, 'w');
  const inventory = await panel('2', 'Inventory');
  assert.equal((await panel('Down', 'Inventory')).console.row, 1);
  const routing = await panel('3', 'Routes');
  assert.deepEqual(routing.field.workshop.routes, held.field.workshop.routes);
  const back = await panel('1');
  assert.deepEqual(crusher(back), stalled);
  assert.equal(back.field.pack.search, 'w');
  assert.equal(back.field.pack.cursor, filtered.field.pack.cursor);
  await panel('Backspace');
  assert.deepEqual(back.field.items, spent);
  await panel('Space');
  const resumed = await step(90);
  assert.ok(crusher(resumed).running && crusher(resumed).progress > stalled.progress);

  const finished = await step(450);
  assert.deepEqual(crusher(finished).input, {});
  assert.deepEqual(crusher(finished).output, { 'Crushed copper': 2 });
  assert.equal(crusher(finished).produced, initial.produced + 2);
  assert.deepEqual(finished.field.items, spent);
  await capture();
  const collected = await shiftOutput(game);
  const expected = { ...spent, 'Crushed copper': stock['Crushed copper'] + 2 };
  assert.deepEqual(collected.field.items, expected);
  assert.deepEqual(crusher(collected).output, {});
  const repeated = await shiftOutput(game);
  assert.ok(repeated.console.open);
  assert.deepEqual(repeated.field.items, expected);
  assert.deepEqual(crusher(repeated), crusher(collected));

  // Between batches cycle all four recipes. Cancel a grab without closing the station.
  assert.equal(crusher(await panel('R')).job, 'Grind coal');
  assert.equal(crusher(await panel('R')).job, 'Crush tin');
  assert.equal(crusher(await panel('R')).job, 'Crush iron');
  assert.equal(crusher(await panel('R')).job, initial.job);
  const grabbed = await panel('Enter');
  assert.ok(grabbed.field.pack.moving);
  const cancelled = await panel('Escape');
  assert.ok(!cancelled.field.pack.moving);
  assert.deepEqual(cancelled.field.pack.slots, grabbed.field.pack.slots);
  assert.deepEqual(cancelled.field.items, expected);

  // Pause before max-load so the extra ore can all be returned untouched.
  await panel('Space');
  await step(1, ['Shift', 'G']);
  const full = await step(3);
  assert.deepEqual(crusher(full).input, { 'Copper ore': expected['Copper ore'] });
  assert.ok(!full.field.items['Copper ore']);
  const closed = await press('Escape');
  assert.ok(!closed.console.open && !closed.paused && !closed.pack);
  assert.ok(closed.field.hud.visible && !closed.field.hud.packVisible);
  const done = await press('U');
  assert.deepEqual(done.field.items, expected);
  assert.deepEqual(crusher(done).input, {});
  assert.equal(crusher(done).produced, initial.produced + 2);
  // Real hit testing with normalized coordinates at both supported test sizes.
  const station = await panel('I');
  const pointer = (xy, keys = []) =>
    game.perform({ op: 'step', frames: 2, pointer: xy, left: true, keys });
  function slot(name) {
    const [n] = station.field.pack.slots.find(([, item]) => item === name);
    const small = process.env.SOLFALL_MCP_SMALL === '1';
    const x = small ? 0.086 + 0.062 * (n % 10) : 0.085 + 0.0675 * (n % 10);
    const y = small ? 0.419 + 0.070 * Math.floor(n / 10) : 0.397 + 0.077 * Math.floor(n / 10);
    return [x, y];
  }
  async function drag(name, target) {
    const grab = await pointer(slot(name));
    assert.ok(grab.field.pack.moving && grab.field.pack.selected === name);
    await pointer(target);
    const result = await step(2);
    assert.ok(!result.field.pack.moving);
    return result;
  }
  const input = [0.30, 0.12];
  const outside = await drag('Copper ore', [0.99, 0.99]);
  assert.deepEqual(outside.field.items, expected);
  assert.deepEqual(crusher(outside).input, {});
  const incompatible = await drag('Wood', input);
  assert.ok(incompatible.console.notice);
  assert.deepEqual(incompatible.field.items, expected);
  assert.deepEqual(crusher(incompatible).input, {});
  const dropped = await drag('Copper ore', input);
  assert.deepEqual(crusher(dropped).input, crusher(full).input);
  assert.deepEqual(dropped.field.items, full.field.items);
  // Return one from the paused inlet, then quick-load the returned stack.
  await game.perform({op:'step',frames:2,pointer:input,wheel:1});
  const returned=await step(2);
  assert.equal(returned.field.items['Copper ore'],1);
  const [n]=returned.field.pack.slots.find(([,name])=>name==='Copper ore');
  assert.equal(n,station.field.pack.slots.find(([,name])=>name==='Copper ore')[0]);
  await pointer(slot('Copper ore'), ['Shift']);
  const stacked = await step(3);
  assert.deepEqual(crusher(stacked).input, crusher(full).input);
  assert.deepEqual(stacked.field.items, full.field.items);
  await game.perform({op:'step', frames:2, pointer:[0.98,0.98]});

  // Pull the only pipe, resume, and verify a missing supply blocks the batch.
  await panel('3', 'Routes');
  const unlinked = await panel('Enter', 'Routes');
  assert.equal(unlinked.field.workshop.links, 0, unlinked.console.notice);
  await panel('1');
  await panel('Space');
  const cold = await step(90);
  assert.ok(!crusher(cold).running && !crusher(cold).paused);
  assert.equal(crusher(cold).progress, 0);
  assert.deepEqual(crusher(cold).input, crusher(stacked).input);
  assert.match(crusher(cold).status, /steam|boiler/i);
  await capture();

  // Saving from a held stack closes the panel without leaking the gesture.
  assert.ok((await pointer(slot('Wood'))).field.pack.moving);
  const saving = await game.perform({ op: 'step', frames: 1, keys: ['F6'], left: true });
  assert.ok(!saving.console.open && !saving.field.pack.moving);
  const immediate = await step(1, ['Tab']);
  assert.ok(immediate.pack && !immediate.field.pack.moving);
  await step(3);
  await press('Escape');
  let saved = await game.state();
  for (let i = 0; i < 120 && saved.saves.busy; i++) saved = await step(1);
  assert.equal(saved.saves.saved, 1);
  let loadedAgain = await press('F9');
  for (let i = 0; i < 120 && loadedAgain.saves.busy; i++) loadedAgain = await step(1);
  assert.equal(loadedAgain.saves.restores, 2);
  const reopened = await panel('I');
  assert.deepEqual(crusher(reopened), crusher(cold));
  assert.deepEqual(reopened.field.items, cold.field.items);
  assert.ok(!reopened.field.pack.moving);
  writeFileSync(join(cwd, 'crusher.json'), JSON.stringify({
    sha256, opened, running, rejected, held, inventory, routing, resumed, finished, collected, repeated, full, done,
    incompatible, dropped, stacked, cold, reopened,
  }, null, 2));
  console.log('Crusher passed. One ore yielded two crushed copper once.', reopened.frame, 'frames');
}, { layout: 1 });
