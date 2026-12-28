// Save with player controls in a fresh hidden valley. Never confirm a quit.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
if (process.argv.includes('--720')) process.env.SOLFALL_MCP_720 = '1';
const hd = process.env.SOLFALL_MCP_720 === '1';
const small = process.env.SOLFALL_MCP_SMALL === '1';
assert.ok(!(hd && small), 'Choose one window size');
const [w, h, scale] = hd ? [1280, 720, 0.8] : small ? [800, 500, 0.6] : [960, 540, 0.6];
const menuButton = [scale * (40 + 450) / w, 0.5 + scale * (287 - 392) / h];
const row = i => [scale * 316 / w, 0.5 + scale * (-97 + 82 * i) / h];
const home = ['Save shift', 'Save and quit', 'Quit without saving', 'Back'];
const slots = ['Slot 1', 'Slot 2', 'Slot 3', 'Back'];

await withGame(async game => {
  const { step, perform, capture } = game;
  const { press, aim, take } = controls(game);
  const start = await step(18);
  assert.ok(start.hidden && start.low && !start.paused);
  assert.equal(start.title, null);
  assert.equal(start.saveMenu, null);
  assert.equal(start.saves.layout, 0);
  assert.equal(start.saves.slot, 1);
  assert.deepEqual(start.field.items, {});
  const root = realpathSync(game.cwd);
  assert.match(root, /[\\/]captures[\\/]mcp-[^\\/]+$/i);
  const path = name => join(root, 'saves', name);
  const original = path('manual-2.sav');
  const backup = path('manual-2.bak1');
  const concurrent = path('manual-1.sav');

  async function click(pointer, frames = 2) {
    await perform({ op: 'step', frames: 2, pointer });
    await perform({ op: 'step', frames, pointer, left: true });
    return step(3);
  }
  async function until(s, ready, advance = () => step(1)) {
    for (let i = 0; i < 180 && !ready(s); ++i) s = await advance();
    assert.ok(ready(s), JSON.stringify({ menu: s.saveMenu, saves: s.saves, message: s.field.message }));
    return s;
  }
  let frozen;
  function paused(s) {
    assert.ok(s.paused && !s.pack && !s.console.open && !s.guide.open && !s.graphics.open);
    assert.equal(s.title, null);
    assert.equal(s.field.ticks, frozen.field.ticks, 'The factory ran behind the save menu');
    assert.deepEqual(s.field.items, frozen.field.items);
    assert.deepEqual(s.field.swing, frozen.field.swing, 'A menu click reached the player’s hand');
    assert.deepEqual(s.feet, frozen.feet);
    assert.equal(s.yaw, frozen.yaw);
    assert.equal(s.pitch, frozen.pitch);
    assert.equal(s.saves.layout, 0);
    assert.equal(s.saves.restores, frozen.saves.restores);
    assert.equal(s.saves.recovery, 0);
    return s;
  }
  function page(s, names, selected, heading) {
    const menu = paused(s).saveMenu;
    assert.ok(menu, 'Expected the paused save menu');
    assert.deepEqual(menu.rows.map(r => r.name), names);
    assert.ok(menu.rows.every(r => r.enabled));
    if (selected !== undefined) assert.equal(menu.selected, selected);
    if (heading) assert.equal(menu.heading, heading);
    return menu;
  }
  async function doubleClick(i, names, selected, heading) {
    const pointer = row(i);
    await perform({ op: 'step', frames: 2, pointer });
    const down = () => perform({ op: 'step', frames: 1, pointer, left: true });
    const first = await down();
    page(await step(7), names, selected, heading);
    const second = await down();
    assert.equal(second.frame - first.frame, 8);
    const after = await step(3);
    page(after, names, selected, heading);
    assert.deepEqual(after.saves, first.saves, 'A double-click started a save');
  }
  async function open(checkShortcut = false) {
    frozen = await press('Escape');
    assert.equal(paused(frozen).saveMenu, null);
    if (checkShortcut) {
      page(await press('F6'), home, 0, 'Save / quit');
      const back = paused(await press('Escape'));
      assert.equal(back.saveMenu, null);
      assert.deepEqual(back.saves, frozen.saves, 'F6 in pause wrote a save');
    }
    page(await click(menuButton, 6), home, 0, 'Save / quit');
  }
  async function resume(s) {
    assert.equal(paused(s).saveMenu, null, 'Expected the ordinary pause screen');
    const live = await press('Escape');
    assert.ok(!live.paused && !live.saveMenu && !live.pack,
      JSON.stringify({ paused: live.paused, menu: live.saveMenu, pack: live.pack }));
    // A finished gather still records the last swing's tick and duration.
    assert.deepEqual(live.field.swing, frozen.field.swing, 'Resume triggered another swing');
    assert.ok((await step(12)).field.ticks > frozen.field.ticks);
  }
  async function result(s, heading, count) {
    const end = await until(s, v => !v.saves.busy && v.saveMenu?.heading === heading);
    page(end, ['Back'], 0, heading);
    assert.equal(end.saves.saved, count);
    assert.equal(end.saves.slot, 2);
    return end;
  }
  async function saveHolding(input, count) {
    const hold = () => perform({ op: 'step', frames: 2, ...input });
    await until(await hold(), s => !s.saves.busy && s.saveMenu?.heading === 'Shift saved', hold);
    page(await hold(), ['Back'], 0, 'Shift saved');
    await result(await step(3), 'Shift saved', count);
  }
  async function gather(total) {
    await aim(1.72, 0.16, -3.3);
    await take('Wood', total, 'C');
    await step(30);
  }

  if (start.smooth) await press('F4');
  await gather(4);
  await open(true);
  console.log('Save / quit', await capture());
  await step(9, ['W', 'F6', 'Tab'], [4, -2]);
  const untouched = await step(4, ['F7', 'F9', 'J']);
  page(untouched, home, 0);
  assert.deepEqual(untouched.saves, start.saves);
  page(await press('G'), home, 0);
  // Simulate switching away and returning without changing desktop focus.
  const away = await perform({ op: 'step', frames: 12, background: true, keys: ['Tab', 'G'] });
  assert.ok(away.background);
  page(away, home, 0);
  const back = await step(4);
  assert.ok(!back.background);
  page(back, home, 0);

  // Inspect both exit paths, then back out without activating either one.
  const warning = paused(await click(row(2))).saveMenu;
  assert.equal(warning.heading, 'Leave this shift?');
  assert.equal(warning.selected, 1);
  assert.equal(warning.rows[1].name, 'Back');
  console.log('Unsaved progress', await capture());
  page(await press('Escape'), home);
  page(await click(row(1)), slots, 0, 'Save and quit');
  page(await press('Escape'), home);
  await resume(await press('Escape'));
  assert.ok(!existsSync(original));

  // Choose the second manual slot. One held Enter must write only once.
  await open();
  const empty = page(await press('Enter'), slots, 0, 'Save shift');
  assert.ok(empty.rows.slice(0, 3).every(r => /empty/i.test(r.detail)));
  page(await press('Down'), slots, 1, 'Save shift');
  console.log('Manual slots', await capture());
  await saveHolding({ keys: ['Enter'] }, 1);
  const first = readFileSync(original);
  assert.ok(first.length > 24 && !existsSync(backup));
  console.log('Saved', await capture());
  await resume(await press('Enter'));

  // Earn four more wood, then prove F9 restored what was actually saved.
  await gather(8);
  const loaded = await until(await press('F9'), s => !s.saves.busy && s.saves.restores === 1);
  assert.equal(loaded.saves.slot, 2);
  assert.deepEqual(loaded.field.items, { Wood: 4 });
  await gather(8);
  await open();
  // Save and quit shares a hitbox with Slot 2. That slot is already
  // occupied, so even a regression here cannot close this test window.
  await doubleClick(1, slots, 1, 'Save and quit');
  page(await press('Escape'), home);
  page(await click(row(0)), slots, 1, 'Save shift');
  page(await press('Enter'), ['Replace save', 'Back'], 1, 'Replace Slot 2?');
  console.log('Replace confirmation', await capture());
  page(await press('Enter'), slots, 1, 'Save shift');
  assert.deepEqual(readFileSync(original), first);
  assert.ok(!existsSync(backup));

  // Another process fills a slot after this menu listed it as empty.
  // Only create a new file under this run's private, non-redirected saves.
  assert.equal(realpathSync(join(root, 'saves')), join(root, 'saves'));
  writeFileSync(concurrent, first, { flag: 'wx' });
  const stale = await result(await click(row(0)), 'Save failed', 1);
  assert.match(stale.saveMenu.note, /chang|again|updated/i);
  console.log('Slot changed', await capture());
  assert.deepEqual(readFileSync(concurrent), first);
  assert.ok(!existsSync(path('manual-1.bak1')));
  page(await press('Enter'), home);

  // The new save in Slot 1 now sits directly over the Replace action.
  page(await press('Enter'), slots, 1, 'Save shift');
  await doubleClick(0, ['Replace save', 'Back'], 1, 'Replace Slot 1?');
  assert.deepEqual(readFileSync(concurrent), first);
  assert.ok(!existsSync(path('manual-1.bak1')));
  page(await press('Escape'), slots, 1, 'Save shift');

  // The same pointer covers Replace and the following Back button. Holding
  // it through completion must leave the player on the saved page.
  page(await click(row(1)), ['Replace save', 'Back'], 1, 'Replace Slot 2?');
  await perform({ op: 'step', frames: 2, pointer: row(0) });
  await saveHolding({ pointer: row(0), left: true }, 2);
  assert.deepEqual(readFileSync(backup), first);
  assert.notDeepEqual(readFileSync(original), first);
  assert.deepEqual(readFileSync(concurrent), first);
  assert.ok(!existsSync(path('manual-3.sav')) && !existsSync(path('auto.sav')));
  await resume(await press('Escape'));
  assert.deepEqual((await game.state()).field.items, { Wood: 8 });
  console.log('Pause, manual save, restore, stale slot, safe cancellation and replacement passed.', w, h);
}, { layout: 0, lowGraphics: true });
