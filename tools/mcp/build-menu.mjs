// A fresh character earns the first workbench by hand. No inventory injection.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { press, aim, take } = controls(game);
  const { perform, step, capture } = game;
  const shop = s => s.field.workshop;
  const bar = s => s.field.hud.slots;
  // The panel is centered. The default and 720p test windows scale proportionally.
  const small = process.env.SOLFALL_MCP_SMALL === '1' && process.env.SOLFALL_MCP_720 !== '1';
  const [width, height] = small ? [800, 500] : [960, 540];
  const at = (x, y) => [0.5 + (x - 620) * 0.6 / width, 0.5 + (y - 374) * 0.6 / height];
  const card = i => at(146 + 264 * (i % 3), 116 + 60.5 * Math.floor(i / 3));
  const slot = i => at(80 + i * 120, 616);
  async function tap(pointer, input = { left: true }) {
    await perform({ op: 'step', frames: 1, pointer, ...input });
    return step(3);
  }
  async function drag(from, to) {
    for (const pointer of [from, at(381, 310), to]) {
      await perform({ op: 'step', frames: 2, pointer, left: true });
    }
    return perform({ op: 'step', frames: 3, pointer: to });
  }
  async function checkpoint(key) {
    let s = await press(key);
    for (let n = 0; s.saves.busy && n < 120; n++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
    assert.match(s.field.message, key === 'F6' ? /Saved Slot 1/ : /Loaded Slot 1/);
    return s;
  }
  const start = await step(30);
  assert.ok(start.hidden && !start.pack && !start.paused);
  if (start.smooth) await press('F4');
  await aim(1.72, 0.16, -3.3);
  await take('Wood', 4, 'C');
  await press('Tab');
  assert.deepEqual((await press('L')).field.pack.slots, [[0, 'Wood', true]]);
  await press('Escape');
  await aim(-4, 0, 0);
  const open = await press('B');
  assert.ok(shop(open).buildMenu && !open.pack && !open.field.hud.visible);
  assert.equal(shop(open).building, null);
  await tap(card(0), {});
  await capture();
  const cancelled = await drag(card(0), at(817, 510));
  assert.ok(shop(cancelled).buildMenu && bar(cancelled)[8] == null);
  const bound = await drag(card(0), slot(8));
  assert.equal(bar(bound)[8].build, 'Workbench');
  assert.ok(shop(bound).buildMenu);
  const both = await tap(card(1), { keys: ['Shift', '0'] });
  assert.equal(bar(both)[9].build, 'Hearth');
  assert.deepEqual(both.field.items, open.field.items);
  await capture();
  // Browsing must never commit a pending assignment. Repeating the same
  // assignment keeps the shortcut until the player explicitly clears it.
  await tap(slot(8));
  const browsing = await press('Next');
  assert.ok(shop(browsing).buildMenu);
  assert.equal(bar(browsing)[8].build, 'Workbench');
  assert.equal(bar(await drag(card(0),slot(8)))[8].build, 'Workbench');
  assert.equal(bar(await tap(card(1), { keys: ['Shift', '0'] }))[9].build, 'Hearth');
  assert.equal(bar(await tap(card(1), { keys: ['Ctrl', '0'] }))[9], null);
  await tap(card(1), { keys: ['Shift', '0'] });
  const metal = await tap(at(634, 41));
  assert.ok(shop(metal).buildMenu);
  await tap(card(3), { keys: ['Shift', '7'] });
  await capture();
  const back = await press('Escape');
  assert.ok(!back.paused && !back.pack && !shop(back).buildMenu);
  assert.equal(bar(back)[6].build, 'Window wall');
  assert.deepEqual(bar(back).slice(8).map(s => s.build), ['Workbench', 'Hearth']);
  await capture();
  await press('Tab');
  await capture();
  await press('Escape');
  await checkpoint('F6');
  await press('B');
  assert.equal(bar(await tap(slot(8), { right: true }))[8], null);
  await press('B');
  const loaded = await checkpoint('F9');
  assert.equal(bar(loaded)[8].build, 'Workbench');
  assert.equal(shop(await press('9')).building, 'Workbench');
  const next = await tap([0.5, 0.5], { wheel: -1 });
  assert.equal(shop(next).building, 'Hearth');
  assert.ok(bar(next)[9].active);
  const empty = await press('1');
  assert.equal(shop(empty).building, null);
  assert.deepEqual(empty.field.items, open.field.items);
  await press('B');
  // The mouse and keyboard close on the same frame. Nothing underneath can act.
  const preview = await tap(card(0), { left: true, keys: ['C', 'E', 'J', 'W'] });
  assert.ok(!shop(preview).buildMenu && !preview.paused && !preview.pack);
  assert.equal(shop(preview).building, 'Workbench');
  assert.equal(shop(preview).stations.length, 0);
  assert.deepEqual(preview.field.items, open.field.items);
  const locked = await press('E');
  assert.match(shop(locked).instructions, /Unlock Wood/);
  assert.equal(shop(locked).stations.length, 0);
  assert.deepEqual(locked.field.items, open.field.items);
  await capture();
  await press('Escape');
  await press('Tab');
  await tap([0.085, 0.235], {});
  assert.deepEqual((await press('L')).field.pack.slots, [[0, 'Wood', false]]);
  await press('Escape');
  const ready = await press('9');
  assert.match(shop(ready).instructions, /Ready to place/);
  await capture();
  const built = await press('E');
  assert.equal(shop(built).stations.length, 1);
  assert.equal(shop(built).stations[0].kind, 'Workbench');
  assert.equal(built.field.items.Wood ?? 0, 0);
  assert.equal(bar(built)[8].build, 'Workbench');
  assert.equal(shop(await press('9')).building, 'Workbench');
  assert.equal(shop(await press('E')).stations.length, 1);
  await press('Escape');
  await press('B');
  await tap(card(3), { right: true }); // Keep crusher costs while crossing other cards.
  await tap(card(4), {});
  await tap(card(5), {});
  await tap(at(905, 186), {});
  await capture();
  const bill = await tap(at(905, 186));
  assert.ok(!shop(bill).buildMenu && bill.pack && bill.field.pack.book);
  assert.equal(bill.field.pack.recipe, 'Form bronze casing');
  const job = await press('M');
  assert.equal(job.field.crafting?.recipe, 'Form bronze casing');
  assert.deepEqual(job.field.items, built.field.items);
  await capture();
  console.log('Build menu, component inspection, drag, cancellation and keyboard bindings, persistence, wheel and paid placement passed.');
}, { layout: 0 });
