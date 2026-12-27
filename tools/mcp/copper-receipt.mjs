// Use only the private crusher checkpoint written by steam.mjs.
import assert from 'node:assert/strict';
import { constants, copyFileSync, mkdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { face, machine } from './progress/kit.mjs';
import { withGame } from './session.mjs';

assert.ok(process.env.SOLFALL_CRUSHER_SAVE, 'Set SOLFALL_CRUSHER_SAVE to the steam.mjs checkpoint');
const source = realpathSync(process.env.SOLFALL_CRUSHER_SAVE);
assert.match(source, /[\\/]captures[\\/]mcp-[^\\/]+[\\/]saves[\\/]manual-1\.sav$/i);

await withGame(async game => {
  const { press, aim } = controls(game);
  const { step, capture, perform } = game;

  async function checkpoint(key) {
    let s = await press(key);
    for (let i = 0; s.saves.busy && i < 120; i++) s = await step(1);
    assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
    assert.match(s.field.message, key === 'F6' ? /Saved Slot 1/ : /Loaded Slot 1/);
    return s;
  }

  const start = await step(30);
  assert.ok(start.hidden && start.low && start.saves.slot === 1);
  const saves = join(game.cwd, 'saves');
  mkdirSync(saves, { recursive: true });
  copyFileSync(source, join(saves, 'manual-1.sav'), constants.COPYFILE_EXCL);
  const ready = await checkpoint('F9');
  const shop = ready.field.workshop;
  const hearth = shop.stations.find(s => s.kind === 'Hearth').id;
  assert.equal(machine(ready, shop.target).output['Crushed copper'], 2);
  await press('U');
  assert.equal((await press('Z')).field.items['Crushed copper'], 2);

  const pack = (await press('Tab')).field.pack;
  const [n] = pack.slots.find(([, name]) => name === 'Crushed copper');
  await perform({ op: 'step', frames: 3, pointer: slot(n) });
  const one = await press('Q');
  assert.equal(one.field.drops.length, 1);
  assert.equal(one.field.items['Crushed copper'], 1);
  const [ore] = pack.slots.find(([, name]) => name === 'Copper ore');
  await perform({ op: 'step', frames: 3, pointer: slot(ore) });
  assert.equal((await press('Q')).field.drops.length, 2);
  await press('Escape');
  await face(game, hearth);
  await press('C');
  await step(300);
  const first = await press('Z');
  assert.equal(first.field.items.Copper, 1);
  assert.match(first.field.message, /1\/2/);
  await capture();
  await checkpoint('F6');
  await checkpoint('F9');
  const page = (await press('J')).guide;
  assert.equal(page.title, 'Double copper');
  assert.match(page.detail, /1\/2/);
  assert.match(page.action, /dropped copper/);
  assert.equal(page.preview.name, 'Dropped copper');
  await capture();
  const tracked = await press('Enter');
  assert.ok(tracked.guide.visible);
  await aim(0, 0, -2);
  await capture();
  const pickup = () => perform({ op: 'step', frames: 2, pointer: [0.5, 0.5], right: true });
  const newer = await pickup();
  assert.equal(newer.field.drops.length, 1);
  assert.ok(newer.guide.tracked);
  await step(3);
  const recovered = await pickup();
  assert.equal(recovered.field.items['Crushed copper'], 1);
  assert.equal(recovered.field.drops.length, 0);
  assert.ok(!recovered.guide.tracked);
  await step(3);
  assert.match((await press('J')).guide.detail, /in your pack/);
  await press('Escape');

  await face(game, hearth);
  await press('C');
  await step(60);
  await press('P');
  assert.match((await press('J')).guide.action, /Resume/);
  await press('Escape');
  await press('P');
  await step(250);
  const finished = await press('Z');
  assert.equal(finished.field.items.Copper, 2);
  assert.match(finished.field.message, /Copper doubled.*1 ore.*2 ingots.*Research unlocked/s);
  await capture();
  assert.equal((await press('J')).guide.chapter, 'Industry');
  await press('Escape');
  await checkpoint('F6');
  await checkpoint('F9');
  assert.doesNotMatch((await step(5)).field.message, /Research unlocked/);
  console.log('Split copper, dropped piece, save, manual recovery, paused smelt and unlock passed.');
}, { layout: 1 });

function slot(n) {
  return [0.085 + (n % 10) * 0.0675, 0.235 + Math.floor(n / 10) * 0.11];
}
