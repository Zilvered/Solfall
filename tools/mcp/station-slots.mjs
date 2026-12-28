// Reopen the private steam checkpoint and operate four stations by pointer.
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
  const { press } = controls(game);
  const { step, capture, perform } = game;
  const start = await step(8);
  assert.ok(start.hidden && start.low && start.saves.slot === 1);
  const saves = join(game.cwd, 'saves');
  mkdirSync(saves, { recursive: true });
  copyFileSync(source, join(saves, 'manual-1.sav'), constants.COPYFILE_EXCL);
  let ready = await press('F9');
  for (let i = 0; ready.saves.busy && i < 120; i++) ready = await step(1);
  assert.ok(!ready.saves.busy && !ready.saves.recovery && ready.saves.restores === 1, ready.field.message);

  async function click(pointer, button = 'left') {
    await perform({ op: 'step', frames: 2, pointer, [button]: true });
    return step(2);
  }
  async function open(kind) {
    const id = ready.field.workshop.stations.find(m => m.kind === kind).id;
    await face(game, id);
    const opened = await click([0.5, 0.5], 'right');
    assert.ok(opened.console.open && opened.console.tab === 'Station');
    return id;
  }
  async function close() {
    const s = await press('Escape');
    assert.ok(!s.console.open && !s.paused);
  }

  const crusher = await open('Steam crusher');
  const output = [0.75, 0.13];
  assert.equal(machine(ready, crusher).output['Crushed copper'], 2);
  await capture();
  const first = await click(output, 'right');
  assert.equal(machine(first, crusher).output['Crushed copper'], 1);
  assert.equal(first.field.items['Crushed copper'], 1);
  const collected = await click(output);
  assert.deepEqual(machine(collected, crusher).output, {});
  assert.equal(collected.field.items['Crushed copper'], 2);
  assert.deepEqual((await click(output)).field.items, collected.field.items);
  await close();

  const hearth = await open('Hearth');
  const coal = [0.84, 0.50];
  const oreSlot = collected.field.pack.slots.find(([, item]) => item === 'Crushed copper');
  assert.ok(oreSlot && oreSlot[0] < 10, 'expected crushed ore in the first pack row');
  const hoverOre = () => perform({op:'step',frames:3,pointer:[0.085 + oreSlot[0] * 0.066, 0.399]});
  await hoverOre();
  const locked = await press('L');
  assert.ok(locked.field.pack.slots.find(([i]) => i === oreSlot[0])[2]);
  const rejected = await click([0.30, 0.13]);
  assert.deepEqual(rejected.field.items, collected.field.items);
  assert.equal(machine(rejected, hearth).input['Crushed copper'] ?? 0, 0);
  await capture();
  await hoverOre();
  assert.ok(!(await press('L')).field.pack.slots.find(([i]) => i === oreSlot[0])[2]);
  const loaded = await click([0.30, 0.13]);
  assert.equal(machine(loaded, hearth).input['Crushed copper'], 1);
  assert.equal(loaded.field.items['Crushed copper'], 1);
  const fuel = await click(coal);
  assert.equal(fuel.field.items.Coal, loaded.field.items.Coal - 1);
  assert.equal(machine(fuel, hearth).input.Coal, machine(loaded, hearth).input.Coal + 1);
  const returned = await click(coal, 'right');
  assert.deepEqual(returned.field.items, loaded.field.items);
  await capture();
  const topUp = await click([0.84, 0.70]);
  assert.equal(machine(topUp, hearth).input['Crushed copper'], 2);
  assert.equal(topUp.field.items['Crushed copper'] ?? 0, 0);
  const blocked = await click([0.78, 0.75]);
  assert.match(blocked.console.notice, /pause/i);
  assert.deepEqual(machine(blocked, hearth).input, machine(topUp, hearth).input);
  await click([0.88, 0.75]); // Recipes and retrofits
  await click([0.19, 0.23]); // Back to slots
  assert.ok((await game.state()).field.hud.packVisible);
  await close();

  const boiler = await open('Boiler');
  const more = await click(output);
  assert.equal(more.field.items.Coal, returned.field.items.Coal - 1);
  assert.equal(machine(more, boiler).input.Coal, machine(ready, boiler).input.Coal + 1);
  await capture();
  await close();

  await open('Workbench');
  const pick = await click([0.83, 0.36]);
  assert.equal(pick.field.items['Stone pick'], (ready.field.items['Stone pick'] ?? 0) + 1);
  assert.equal(pick.field.items.Wood ?? 0, ready.field.items.Wood - 2);
  await close();
  console.log('Station slots passed: collected once, loaded ore and fuel, returned fuel, bounded top-up, protected live batch, crafted pick.');
}, { layout: 1 });
