// Friends edition. Every save is created by this executable, in a temporary MCP profile.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { checkpoint } from './progress/industrial.mjs';
import { withGame } from './session.mjs';

const small = process.argv.includes('--small');
const hd = process.argv.includes('--720');
assert.ok(small !== hd, 'Pass --small or --720');
process.env[small ? 'SOLFALL_MCP_SMALL' : 'SOLFALL_MCP_720'] = '1';
const [width, height, scale] = small ? [800, 500, 0.6] : [1280, 720, 0.8];
const options = { layout: 0, title: true, lowGraphics: true };
const ordinary = cwd => join(cwd, 'saves', 'manual-1.sav');
const slot = (cwd, ext = 'sav') => join(cwd, 'saves', 'machine-tour', 'manual-1.' + ext);

async function click(game, x, y) {
  const pointer = [x / width, y / height];
  await game.perform({ op: 'step', frames: 2, pointer });
  await game.perform({ op: 'step', frames: 2, pointer, left: true });
  return game.step(4);
}

async function openTour(game, resume) {
  const home = await game.step(12);
  assert.ok(home.hidden && home.low && home.field.demo && !home.field.machineTour);
  assert.equal(home.title.heading, 'First Plate Demo');
  assert.equal(home.title.rows[3].name, 'Machine tour');
  assert.equal(home.title.rows[0].enabled, true);
  const sub = await click(game, scale * 316, height / 2 + scale * 86);
  assert.equal(sub.title.heading, 'Machine tour');
  assert.deepEqual(sub.title.rows.map(r => r.name),
    ['Continue tour', 'Start fresh tour', 'Load tour', 'Back']);
  assert.equal(sub.title.selected, resume ? 0 : 1);
  assert.equal(sub.title.rows[0].enabled, resume);
  assert.equal(sub.title.rows[2].enabled, resume);
  return sub;
}

async function settle(game, ready) {
  let s = await game.step(5);
  for (let i = 0; !ready(s) && i < 120; i++) s = await game.step(2);
  assert.ok(ready(s), JSON.stringify({ title: s.title, saves: s.saves, message: s.field.message }));
  return s;
}

function verifyFactory(s) {
  assert.ok(s.field.machineTour && !s.field.demo && !s.field.quick_gather);
  assert.ok(!s.paused && !s.pack && !s.console.open && !s.title);
  assert.match(s.field.objective, /Find a machine/);
  const { stations, routes } = s.field.workshop;
  assert.equal(stations.length, 43);
  assert.equal(new Set(stations.map(m => m.kind)).size, 21);
  assert.equal(routes.length, 39);
  assert.equal(new Set(routes.map(r => r.kind)).size, 4);
  assert.ok(routes.every(r => r.transfers > 0));
  assert.deepEqual(s.field.hud.slots.slice(0, 4).map(v => v.item),
    ['Iron pick', 'Iron axe', 'Iron shovel', 'Water pail']);
}

async function guide(game) {
  const { press } = controls(game);
  const first = await press('J');
  assert.ok(first.guide.open && first.guide.tour && !first.guide.visible);
  assert.equal(first.guide.title, 'Workbench');
  console.log('Workshop', await game.capture());
  const seen = new Set();
  let page = first.guide;
  for (let i = 0; i < 21; i++) {
    const examples = first.field.workshop.stations.filter(m => m.kind === page.title);
    assert.ok(examples.length && !seen.has(page.title), page.title);
    seen.add(page.title);
    for (const [n, station] of examples.entries()) {
      if (n) page = (await press('Right')).guide;
      assert.equal(page.focus, n);
      assert.ok(page.live.status && page.live.flow);
      assert.ok(page.live.title.endsWith(station.kind + ' #' + station.id));
      assert.equal(page.preview.name, station.kind + ' #' + station.id);
    }
    if (page.title === 'LV drill') console.log('Drills', await game.capture());
    page = (await press('T')).guide;
  }
  assert.equal(page.title, 'Workbench');
  assert.equal((await press('PageDown')).guide.chapter, 'Industry');
  const selected = await click(game, width / 2 - scale * 412, height / 2 - scale * 175);
  assert.equal(selected.guide.title, 'Belt splitter');
  const tracked = await press('Enter');
  assert.ok(tracked.guide.visible && !tracked.guide.open);
  assert.equal(tracked.guide.route.name, selected.guide.preview.name);
  assert.equal((await press('J')).guide.title, 'Belt splitter');
  assert.ok(!(await press('Backspace')).guide.tracked);
  assert.equal((await press('Home')).guide.title, 'Workbench');
  await press('Escape');
  console.log('Inspected all 21 kinds and 43 live examples');
}

let start, tour, binary, normal, saved;
await withGame(async game => {
  start = game.cwd;
  binary = game.sha256;
  const { press } = controls(game);
  const home = await game.step(12);
  assert.equal(home.title.selected, 1);
  console.log('Title', await game.capture());
  await press('Enter');
  await press('Enter');
  const s = await settle(game, s => !s.title && !s.paused);
  assert.ok(s.field.demo && !s.field.machineTour);
  assert.equal(s.field.workshop.stations.length, 0);
  await checkpoint(game, 'F6');
  normal = readFileSync(ordinary(start));
  assert.ok(!existsSync(slot(start)));
}, options);

await withGame(async game => {
  tour = game.cwd;
  assert.equal(game.sha256, binary);
  const { press } = controls(game);
  await openTour(game, false);
  console.log('Tour menu', await game.capture());
  await press('Enter');
  const initial = await settle(game, s => !s.title && !s.paused);
  verifyFactory(initial);
  assert.deepEqual(initial.feet, [-1, 0, 2]);
  assert.equal(initial.field.workshop.target, 1);
  console.log('At the Workbench', await game.capture());
  await checkpoint(game, 'F6');
  saved = readFileSync(slot(tour));
  assert.deepEqual(readFileSync(ordinary(tour)), normal);
  assert.ok(!saved.equals(normal));
  const opened = await game.perform({ op: 'step', frames: 2, pointer: [0.5, 0.5], right: true });
  assert.ok(opened.pack && opened.field.crafting.bench);
  await game.step(2);
  await press('Escape');
  await guide(game);
  await press('R');
  await game.step(28, ['S', 'Shift']);
  const moved = await checkpoint(game, 'F6');
  assert.notDeepEqual(moved.feet, initial.feet);
  assert.deepEqual(readFileSync(slot(tour, 'bak1')), saved);
  await press('R');
  const loaded = await checkpoint(game, 'F9');
  verifyFactory(loaded);
  assert.deepEqual(loaded.feet, moved.feet);
  assert.deepEqual(readFileSync(ordinary(tour)), normal);
}, { ...options, worldsFrom: start });

await withGame(async game => {
  assert.equal(game.sha256, binary);
  const { press } = controls(game);
  await openTour(game, true);
  await press('Enter');
  const loaded = await settle(game, s => !s.title && s.saves.restores === 1);
  verifyFactory(loaded);
  assert.ok(loaded.feet[2] > 3);
  assert.deepEqual(readFileSync(ordinary(game.cwd)), normal);
  console.log('Continued modified tour after restart', await game.capture());
  await press('Escape');
  const menu = (await press('F6')).saveMenu;
  assert.match(menu.detail, /Machine tour/);
  assert.equal(menu.rows[0].name, 'Save tour');
  assert.equal((await press('Enter')).saveMenu.heading, 'Save tour');
  await press('Down');
  await press('Enter');
  const confirmation = await settle(game, s => s.saveMenu?.heading === 'Tour saved');
  assert.match(confirmation.saveMenu.note, /Continue tour/);
  assert.equal(confirmation.saves.slot, 2);
  assert.ok(existsSync(join(game.cwd, 'saves', 'machine-tour', 'manual-2.sav')));
  assert.ok(!existsSync(join(game.cwd, 'saves', 'manual-2.sav')));
  assert.deepEqual(readFileSync(ordinary(game.cwd)), normal);
  console.log('Tour saved from pause', await game.capture());
}, { ...options, worldsFrom: tour });

// Damage only an isolated copy of the tour primary. Recovery must offer
// the earlier tour, and cancelling it must return to the normal save list.
await withGame(async game => {
  assert.equal(game.sha256, binary);
  const { press } = controls(game);
  const path = slot(game.cwd);
  assert.equal(realpathSync(path), path);
  assert.deepEqual(readFileSync(slot(game.cwd, 'bak1')), saved);
  writeFileSync(path, saved.subarray(0, 16));
  await openTour(game, true);
  await press('Down');
  await press('Down');
  assert.equal((await press('Enter')).title.heading, 'Load tour');
  await press('Enter');
  const offer = await settle(game, s => s.saves.recovery === 1);
  assert.match(offer.title.rows[0].name, /use backup/i);
  await press('Escape');
  await press('Escape');
  const home = await press('Escape');
  assert.equal(home.title.heading, 'First Plate Demo');
  assert.equal(home.title.rows[0].enabled, true);
  await click(game, 316 * scale, height / 2 - scale * 124);
  const loaded = await settle(game, s => !s.title && s.saves.restores === 1);
  assert.ok(loaded.field.demo && !loaded.field.machineTour);
  assert.equal(loaded.field.workshop.stations.length, 0);
  assert.deepEqual(readFileSync(ordinary(game.cwd)), normal);
  assert.deepEqual(readFileSync(path), saved.subarray(0, 16));
  console.log('Cancelled tour recovery and continued the original shift');
}, { ...options, worldsFrom: tour });
