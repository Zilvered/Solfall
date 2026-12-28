// Start, restart and recover with virtual input. Only this run supplies profiles.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, realpathSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
if (process.argv.includes('--720')) process.env.SOLFALL_MCP_720 = '1';
const hd = process.env.SOLFALL_MCP_720 === '1';
const small = process.env.SOLFALL_MCP_SMALL === '1';
assert.ok(!(hd && small), 'Choose one title size');
const [width, height, scale] = hd ? [1280, 720, 0.8] : small ? [800, 500, 0.6] : [960, 540, 0.6];
const opts = { layout: 0, title: true, lowGraphics: true };
const tour = process.argv.includes('--machine-tour');
const demo = tour || process.argv.includes('--first-plate-demo');
const homeRows = ['continue', 'new shift', 'load shift', 'settings', 'quit'];
if (tour) homeRows.splice(3, 0, 'machine tour');

function home(s, canContinue) {
  assert.ok(s.hidden && s.low && !s.graphics.open && s.title, JSON.stringify(s.title));
  assert.deepEqual(s.title.rows.map(r => r.name.toLowerCase()), homeRows);
  assert.equal(s.title.heading, demo ? 'First Plate Demo' : 'River Valley');
  assert.equal(s.field.demo, demo);
  if (demo) assert.match(s.title.detail, /first steel plate/);
  assert.equal(s.title.rows[0].enabled, canContinue);
  assert.ok(s.title.rows[s.title.selected].enabled, 'A disabled title row has focus');
}

async function click(game, index) {
  const compact = tour && (await game.state()).title?.rows.length === 6;
  const y = compact ? -124 + 70 * index : -97 + 82 * index;
  const pointer = [scale * 316 / width, 0.5 + scale * y / height];
  await game.perform({ op: 'step', frames: 2, pointer });
  await game.perform({ op: 'step', frames: 2, pointer, left: true });
  return game.step(3);
}

async function until(game, s, ready) {
  for (let i = 0; i < 180 && !ready(s); ++i) s = await game.step(1);
  assert.ok(ready(s), JSON.stringify({ title: s.title, saves: s.saves, message: s.field.message }));
  return s;
}

async function playing(game, s, slot, restores, wood) {
  s = await until(game, s, v => !v.title && !v.paused && !v.saves.busy && !v.saves.recovery);
  assert.equal(s.title, null);
  assert.equal(s.field.demo, demo);
  assert.equal(s.saves.slot, slot);
  assert.equal(s.saves.restores, restores);
  assert.equal(s.saves.layout, 1);
  assert.deepEqual(s.copper, [6, -16], 'The second valley must replace the entire map');
  assert.deepEqual(s.field.items, wood ? { Wood: wood } : {});
  assert.ok(!s.pack && !s.console.open && !s.guide.open);
  assert.equal(s.field.swing, null, 'The menu click reached the player’s hand');
  assert.ok((await game.step(9)).field.ticks > s.field.ticks, 'The valley did not resume');
  console.log('In the valley', await game.capture());
  return s;
}

const earlier = new Date('2020-01-01T00:00:00Z');
let original, restart, binary, first, latest;
await withGame(async game => {
  original = game.cwd;
  binary = game.sha256;
  const { press, aim } = controls(game);
  const start = await game.step(18);
  home(start, false);
  if (demo) assert.match(start.title.note, /do not carry over/);
  console.log('Empty profile', await game.capture());
  home(await click(game, 0), false);
  // Skip unavailable options, then return from a quit confirmation.
  assert.equal((await press('Up')).title.selected, homeRows.indexOf('quit'));
  const quit = await press('Enter');
  assert.equal(quit.title.selected, 1);
  assert.equal(quit.title.rows[1].name, 'Back');
  home(await press('Enter'), false);
  assert.equal((await press('Down')).title.selected, 1);
  await game.step(9, ['W', 'F6'], [3, -2]);
  await game.step(4, ['Tab', 'J', 'F9']);
  const still = await press('Escape');
  home(still, false);
  assert.deepEqual(still.feet, start.feet);
  assert.equal(still.yaw, start.yaw);
  assert.equal(still.pitch, start.pitch);
  assert.equal(still.field.ticks, start.field.ticks);
  assert.ok(!still.pack && !still.guide.open && !still.saves.busy);
  assert.equal(still.saves.saved + still.saves.restores, 0);
  const path = join(game.cwd, 'saves', 'manual-1.sav');
  assert.ok(!existsSync(path));

  const settings = await click(game, homeRows.indexOf('settings'));
  assert.deepEqual(settings.title.rows.map(r => r.name), ['Graphics', 'Audio', 'Back']);
  const graphics = await click(game, 0);
  assert.ok(graphics.graphics.open && graphics.paused && graphics.title === null);
  assert.equal((await press('Escape')).title.heading, 'Settings');
  home(await press('Escape'), false);
  const choose = await click(game, 1);
  assert.equal(choose.title.rows.length, 4);
  assert.match(choose.title.rows[3].name, /back/i);
  assert.ok(choose.title.rows.slice(0, 3).every(row => row.enabled));
  console.log('Choose a valley', await game.capture());
  const fresh = await playing(game, await click(game, 1), 1, 0, 0);
  assert.ok(!existsSync(path), 'New shift must not commit a save before F6 or autosave');
  if (fresh.smooth) await press('F4');
  await aim(2.2, 0.16, -3.3);
  // Two real writes make the primary and backup distinguishable on restart.
  for (const n of [1, 2]) {
    const gathered = await press('C');
    assert.equal(gathered.field.items.Wood, 4 * n, gathered.field.message);
    const saving = await game.step(1, ['F6']);
    assert.ok(saving.saves.busy || saving.saves.saved === n, 'F6 did not start');
    const saved = await until(game, await game.step(2), s => !s.saves.busy && s.saves.saved === n);
    assert.equal(saved.saves.slot, 1);
    if (n === 1) first = readFileSync(path);
    else latest = readFileSync(path);
  }
  assert.notDeepEqual(first, latest);
  assert.deepEqual(readFileSync(join(game.cwd, 'saves', 'manual-1.bak1')), first);
}, opts);

await withGame(async game => {
  restart = game.cwd;
  assert.equal(game.sha256, binary);
  assert.notEqual(restart, original);
  const start = await game.step(18);
  home(start, true);
  assert.equal(start.title.selected, 0);
  console.log('Continue', await game.capture());
  // A different process saves after New shift selected a free manual slot.
  const { press } = controls(game);
  await click(game, 1);
  const auto = join(restart, 'saves', 'auto.sav');
  writeFileSync(auto, first, { flag: 'wx' });
  utimesSync(auto, earlier, earlier);
  const changed = await until(game, await click(game, 1), s => s.title?.note.includes('Saves changed'));
  assert.equal(changed.saves.restores + changed.saves.saved, 0);
  assert.equal(changed.field.ticks, start.field.ticks);
  const warning = await press('Enter');
  assert.equal(warning.title.selected, 1);
  assert.match(warning.title.note, /autosave/i);
  await press('Escape');
  home(await press('Escape'), true);
  assert.equal((await press('Up')).title.selected, 0);
  assert.deepEqual(readFileSync(auto), first);
  // Keep Enter held across the worker handoff. Only one restore may commit.
  const loading = await game.step(1, ['Enter']);
  if (loading.saves.busy) assert.equal(loading.saves.restores, 0);
  await game.step(5, ['Enter']);
  const played = await playing(game, await game.step(3), 1, 1, 8);
  assert.equal(played.saves.saved, 0);
  assert.deepEqual(readFileSync(join(restart, 'saves', 'manual-1.sav')), latest);
}, { ...opts, worldsFrom: original });

// Session two has exited. Add two new slots only to its temporary test saves.
// A truncated header simulates an interrupted write without editing a valid file.
const root = realpathSync(restart);
assert.match(root, /[\\/]captures[\\/]mcp-[^\\/]+$/i);
const saves = realpathSync(join(root, 'saves'));
assert.equal(saves, join(root, 'saves'));
const extra = { 'manual-2.sav': first.subarray(0, 16), 'manual-2.bak1': first, 'manual-3.sav': first };
for (const [name, buffer] of Object.entries(extra)) {
  const path = join(saves, name);
  writeFileSync(path, buffer, { flag: 'wx' });
  utimesSync(path, earlier, earlier);
}

await withGame(async game => {
  assert.equal(game.sha256, binary);
  const { press } = controls(game);
  const intact = () => {
    for (const [name, data] of Object.entries({ ...extra, 'manual-1.sav': latest, 'manual-1.bak1': first, 'auto.sav': first })) {
      assert.deepEqual(readFileSync(join(game.cwd, 'saves', name)), data, name + ' changed');
    }
  };
  const start = await game.step(18);
  home(start, true);
  intact();
  await click(game, 1);
  const full = await click(game, 2);
  assert.equal(full.title.rows.length, 4);
  const confirm = await click(game, 0);
  assert.match(confirm.title.rows[0].name, /start anyway/i);
  assert.equal(confirm.title.selected, 1, 'Back must be the safe default');
  console.log('Full profile confirmation', await game.capture());
  let back = await press('Escape');
  for (let n = 0; n < 3 && back.title.rows.length !== homeRows.length; n++) back = await press('Escape');
  home(back, true);
  intact();

  const slots = await click(game, 2);
  assert.equal(slots.title.rows.length, 5);
  assert.match(slots.title.rows[3].name, /auto/i);
  assert.equal(slots.title.rows[3].enabled, true);
  assert.ok(slots.title.rows[1].enabled, 'A valid backup remains loadable');
  async function offer() {
    const pending = await until(game, await click(game, 1), s => !!s.title && s.saves.recovery === 1);
    assert.match(pending.title.rows[0].name, /use backup/i);
    assert.equal(pending.saves.restores, 0);
    assert.equal(pending.field.ticks, start.field.ticks);
    assert.deepEqual(pending.field.items, {});
  }
  await offer();
  console.log('Recovery choice', await game.capture());
  const cancelled = await press('Escape');
  assert.equal(cancelled.title.heading, slots.title.heading);
  assert.equal(cancelled.saves.recovery, 0);
  assert.equal(cancelled.saves.restores, 0);
  intact();
  await offer();
  await playing(game, await click(game, 0), 2, 1, 4);
  intact();
  console.log('Title, graphics, valley selection, Continue, full slots and recovery passed.');
}, { ...opts, worldsFrom: restart });
