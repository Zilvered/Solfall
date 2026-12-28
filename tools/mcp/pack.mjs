// Start a fresh valley. All inventory changes go through the same controls as a player.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { withGame } from './session.mjs';
import { controls, packSlot, small, starterBench } from './field-kit.mjs';
import { face, machine } from './progress/kit.mjs';

let recovery;
await withGame(async game => {
  const { press, aim, take } = controls(game);
  const { step, perform, capture } = game;
  const pointer = (x, y, buttons = {}) =>
    perform({ op: 'step', frames: 2, pointer: [x, y], ...buttons });
  async function chord(...keys) {
    await step(1, keys);
    return step(3);
  }
  async function checkpoint(key) {
    let state = await press(key);
    for (let i = 0; i < 120 && state.saves.busy; i++) state = await step(1);
    assert.ok(!state.saves.busy && !state.saves.recovery, state.field.message);
    return state;
  }
  const first = await step(30);
  assert.ok(first.hidden && !first.paused && !first.pack);
  if (first.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 12);
  await aim(-1.16, 0.18, -4.6);
  await take('Stone', 32);
  await press('R');
  await step(35, ['W']);
  await aim(3.12, 0.42, -6.9);
  await take('Fiber', 16);
  const starter = await starterBench(game);
  await press('B');
  for (const digit of ['7', '8', '9']) await chord('Shift', digit);
  await press('Escape');
  await press('V');
  await take('Stone pick', 1, '1');
  await take('Hammer', 1, '7');
  await press('Escape');
  await face(game, starter);
  // Reclaim the wood for the split-stack checks and rebuild at the crate later.
  assert.equal((await press('K')).field.items.Wood, 8);
  const start = await press('Tab');
  const { items } = start.field;
  const pack = state => {
    assert.ok(state.hidden && state.pack && !state.paused);
    assert.deepEqual(state.field.items, items);
    return state.field.pack;
  };
  const at = (index, buttons) => pointer(...packSlot(index), buttons);
  async function click(index, buttons = {left:true}) {
    await at(index,buttons);
    return pack(await step(2));
  }
  const original = pack(start);
  assert.deepEqual(original.slots, [[0,'Wood',false],[1,'Stone',false],[2,'Fiber',false]]);
  assert.deepEqual(original.shortcuts.slice(0,2), ['Stone pick','Hammer']);
  assert.deepEqual(original.counts.slice(0,3), [8,29,14]);
  const hotbar = (i, buttons) => pointer(0.145 + i * 0.068, 0.862, buttons);
  for (const i of [6, 7, 8]) assert.ok(start.field.hud.slots[i]?.build);
  // Cross several empty pack cells and release directly onto a build.
  await at(0, {left:true});
  for (const [x,y] of [[0.15,0.34], [0.28,0.46], [0.41,0.58]]) await pointer(x,y,{left:true});
  await hotbar(6, {left:true});
  const moved = await step(2);
  assert.equal(pack(moved).shortcuts[6], 'Wood');
  assert.equal(moved.field.hud.slots[6].count, 8);
  assert.equal(pack(moved).slots.length, 2);
  await at(0);
  assert.equal(pack(await press('7')).counts[0], 8);
  assert.equal(pack(await press('8')).shortcuts[7], 'Wood');
  assert.equal(pack(await press('8')).counts[0], 8);
  await hotbar(8);
  await capture();
  await hotbar(8, {right:true});
  assert.equal((await step(2)).field.hud.slots[8], null);
  await step(18);
  // Split, place one in an empty slot, then double-click to merge stacks.
  assert.equal((await click(0,{right:true})).carried,4);
  assert.equal((await click(3,{right:true})).counts[3],1);
  assert.deepEqual((await click(4)).counts.slice(0,5),[4,29,14,1,3]);
  await click(0);
  assert.equal((await click(0)).carried,8);
  assert.equal(pack(await press('Escape')).moving,false);
  // A second drag with a carried stack distributes. Right paints one per slot.
  await step(18);
  assert.equal((await click(0)).carried, 8);
  await at(3,{left:true});
  await at(4,{left:true});
  assert.deepEqual(pack(await step(2)).counts.slice(0,5),[0,29,14,4,4]);
  await click(3);
  await at(5,{right:true});
  await at(6,{right:true});
  assert.deepEqual(pack(await step(2)).counts.slice(3,7),[2,4,1,1]);
  assert.equal(pack(await press('Escape')).moving,false);
  await at(4);
  assert.ok(pack(await press('L')).slots.some(([n,,lock])=>n===4 && lock));
  await click(4,{keys:['Shift'],left:true});
  assert.equal(pack(await press('S')).counts[4],4);
  await press('L');
  await press('S');
  await at(0);
  // Swapping and scrolling are actual transfers, never duplicate references.
  assert.equal(pack(await press('0')).shortcuts[9],'Wood');
  assert.equal(pack(await press('0')).counts[0],8);
  assert.equal(pack(await at(0,{wheel:-1})).counts[0],7);
  assert.equal(pack(await at(0,{wheel:1})).counts[0],8);
  assert.equal(pack(await press('F')).offhand,'Wood');
  assert.equal(pack(await press('F')).offhand,null);
  const shifted = await click(1,{left:true,keys:['Shift']});
  assert.equal(shifted.shortcuts[2],'Fiber');
  assert.equal(shifted.counts[1],0);
  await pointer(0.98,0.9);
  await chord('Ctrl','F');
  for (const key of ['I','R','O','N','Space','P','I','C','K']) await press(key);
  const iron = pack(await press('Enter'));
  assert.equal(iron.selected,'Iron pick');
  assert.equal(iron.recipe,'Iron pick');
  assert.ok(iron.book && !iron.typing);
  assert.deepEqual(pack(await press('A')).favorites,['IronPick']);
  assert.equal(pack(await press('P')).pinned,'Iron pick');
  await capture();
  await press('Backspace');
  await press('O');
  const ready = pack(await checkpoint('F6'));
  assert.ok(ready.auto && ready.pinned === 'Iron pick');
  await press('N');
  await press('O');
  assert.equal((await checkpoint('F9')).saves.restores,1);
  const restored = await press('1');
  assert.ok(!restored.pack && restored.field.hud.visible);
  assert.equal(restored.field.pack.held,'Stone pick');
  for (const key of ['slots','counts','shortcuts','offhand','pinned','favorites','refill','auto']) {
    assert.deepEqual(restored.field.pack[key],ready[key],key);
  }
  assert.deepEqual(restored.field.items,items);
  await capture();
  // Spend real gathered wood on a workbench and the first manual crate.
  await press('R');
  await aim(-4, 0, 0);
  await press('B');
  await press('1');
  const bench = (await press('E')).field.workshop.stations.find(m => m.kind === 'Workbench');
  assert.ok(bench);
  await face(game, bench.id);
  assert.equal((await press('C')).field.items.Plank, 4);
  await aim(4, 0, 0);
  await press('B');
  let plan = await press('0');
  for (let i = 0; plan.field.workshop.building !== 'Storage crate' && i < 12; ++i) {
    plan = await press('Next');
  }
  assert.equal(plan.field.workshop.building, 'Storage crate');
  const crate = (await press('E')).field.workshop.stations.find(m => m.kind === 'Storage crate');
  assert.ok(crate);
  await face(game, crate.id);
  const opened = await press('I');
  assert.ok(opened.console.open && opened.field.hud.packVisible);
  const stone = opened.field.pack.slots.find(([,name]) => name === 'Stone');
  assert.ok(stone && stone[0] < 10);
  const column = i => 0.096 + i*0.09;
  const packRow = small ? 0.48 : 0.45;
  const quick = {left:true,keys:['Shift']};
  await pointer(column(stone[0]), packRow, quick);
  const stored = await step(2);
  assert.equal(machine(stored, crate.id).output.Stone, items.Stone);
  assert.deepEqual(stored.field.pack.storage, [[0, 'Stone', items.Stone]]);
  assert.equal(stored.field.items.Stone ?? 0, 0);
  await pointer(column(0), 0.14);
  await capture();
  await pointer(column(0), 0.14, {right:true});
  const half = Math.ceil(items.Stone / 2);
  assert.equal((await step(2)).field.pack.carried, half);
  await pointer(column(8), packRow, {left:true});
  const split = await step(2);
  assert.equal(split.field.pack.counts[8], half);
  assert.equal(machine(split, crate.id).output.Stone, items.Stone - half);
  await pointer(column(8), packRow, {left:true});
  await pointer(column(4), 0.14, {left:true});
  const placed = await step(2);
  assert.equal(machine(placed, crate.id).output.Stone, items.Stone);
  assert.deepEqual(placed.field.pack.storage, [[0, 'Stone', items.Stone - half], [4, 'Stone', half]]);
  // Rearrange and split a real stored stack. None of this touches the ledger.
  await pointer(column(4), 0.14, {left:true});
  await pointer(column(9), 0.14, {left:true});
  await step(2);
  await pointer(column(9), 0.14, {right:true});
  await step(2);
  await pointer(column(2), 0.14, {left:true});
  const arranged = await step(2);
  const positions = [[0, 'Stone', items.Stone - half], [2, 'Stone', Math.ceil(half / 2)], [9, 'Stone', Math.floor(half / 2)]];
  assert.deepEqual(arranged.field.pack.storage, positions);
  assert.equal(machine(arranged, crate.id).output.Stone, items.Stone);
  await pointer(column(9), 0.14); // Tooltip must flip clear of the right edge.
  await capture();
  await press('Escape');
  await checkpoint('F6');
  const saved = readFileSync(join(game.cwd, 'saves', 'manual-1.sav'));
  recovery = { saved, positions, id: crate.id, bag: arranged.field.items };
  assert.equal((await checkpoint('F9')).saves.restores, 2);
  await face(game, crate.id);
  assert.deepEqual((await press('I')).field.pack.storage, positions);
  let withdrawn;
  for (const [slot] of positions) {
    await pointer(column(slot), 0.14, quick);
    withdrawn = await step(2);
  }
  assert.deepEqual(withdrawn.field.items, opened.field.items);
  assert.deepEqual(withdrawn.field.pack.storage, []);
  assert.deepEqual(machine(withdrawn, crate.id).output, {});
  await press('Escape');
  console.log('Direct drag, build replacement and clearing, carried-stack painting, locks, wheel, offhand, catalog, chest transfers and saved slot positions passed.');
}, { layout: 0 });

// Simulate a crash between rotating the good save and installing its replacement.
// Only create new files inside a second, disposable test directory.
await withGame(async game => {
  const { press } = controls(game);
  const { saved, positions, id, bag } = recovery;
  const start = await game.step(30);
  assert.ok(start.hidden && !start.saves.busy && start.saves.slot === 1);
  const dir = join(realpathSync(game.cwd), 'saves');
  assert.match(dir, /[\\/]captures[\\/]mcp-[^\\/]+[\\/]saves$/i);
  mkdirSync(dir, { recursive: true });
  const backup = join(dir, 'manual-1.bak1');
  writeFileSync(backup, saved, { flag: 'wx' });
  writeFileSync(join(dir, 'manual-1.tmp'), saved.subarray(0, 24), { flag: 'wx' });
  async function offer() {
    let state = await press('F9');
    for (let i = 0; i < 120 && state.saves.busy; ++i) state = await game.step(1);
    assert.equal(state.saves.recovery, 1, state.field.message);
    assert.equal(state.saves.restores, 0);
    assert.deepEqual(state.field.items, {});
  }
  await offer();
  assert.equal((await press('F6')).saves.recovery, 1);
  assert.equal((await press('F7')).saves.recovery, 0);
  assert.deepEqual(readFileSync(backup), saved);
  await offer();
  const restored = await press('F10');
  assert.equal(restored.saves.restores, 1, restored.field.message);
  assert.deepEqual(restored.field.items, bag);
  await face(game, id);
  assert.deepEqual((await press('I')).field.pack.storage, positions);
  console.log('Interrupted save recovery preserved the pack and all three split chest stacks.');
}, { layout: 0 });
