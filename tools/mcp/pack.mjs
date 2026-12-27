// Start a fresh valley. All inventory changes go through the same controls as a player.
import assert from 'node:assert/strict';
import { withGame } from './session.mjs';
import { controls } from './field-kit.mjs';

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
  await press('V');
  await take('Stone pick', 1, '1');
  await take('Hammer', 1, '2');
  const start = await press('Tab');
  const { items } = start.field;
  const pack = state => {
    assert.ok(state.hidden && state.pack && !state.paused);
    assert.deepEqual(state.field.items, items);
    return state.field.pack;
  };
  const at = (index, buttons) => pointer(0.085 + index*0.066, 0.235, buttons);
  async function click(index, buttons = {left:true}) {
    await at(index,buttons);
    return pack(await step(2));
  }
  const original = pack(start);
  assert.deepEqual(original.slots, [[0,'Wood',false],[1,'Stone',false],[2,'Fiber',false]]);
  assert.deepEqual(original.shortcuts.slice(0,2), ['Stone pick','Hammer']);
  assert.deepEqual(original.counts.slice(0,3), [8,29,14]);
  // Split, place one in an empty slot, drop the remainder, then collect all.
  assert.equal((await click(0,{right:true})).carried,4);
  assert.equal((await click(3,{right:true})).counts[3],1);
  assert.deepEqual((await click(4)).counts.slice(0,5),[4,29,14,1,3]);
  await click(0);
  assert.equal((await click(0)).carried,8);
  assert.equal(pack(await press('Escape')).moving,false);
  // Left-drag over two slots distributes. Dragging right places one per slot.
  await step(18);
  await at(0,{left:true});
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
  console.log('Physical stacks, split and drag, collect, locks, quick moves, wheel, offhand, catalog and reload passed.');
}, { layout: 0 });
