// Reopen the private steam checkpoint and operate four stations by pointer.
import assert from 'node:assert/strict';
import { constants, copyFileSync, mkdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { controls, small } from './field-kit.mjs';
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
    if (kind === 'Workbench') {
      assert.ok(opened.pack && opened.field.crafting?.bench && !opened.console.open);
    } else {
      assert.ok(opened.console.open && opened.console.tab === 'Station');
    }
    return id;
  }
  async function close() {
    const s = await press('Escape');
    assert.ok(!s.console.open && !s.pack && !s.paused);
  }

  const crusher = await open('Steam crusher');
  const output = [0.75, 0.13];
  const recipe = [0.52, 0.078];
  const entry = i => [0.52, small ? 0.154 + i * 0.071 : 0.144 + i * 0.066];
  const row = i => small ? [0.085 + i * 0.063, 0.418] : [0.085 + i * 0.066, 0.399];
  assert.equal(machine(ready, crusher).output['Crushed copper'], 2);
  assert.equal(machine(await press('Z'), crusher).output['Crushed copper'], 2);
  assert.equal((await click(recipe)).field.pack.recipeStart, 0);
  await perform({op:'step', frames:3, pointer:entry(1)});
  await capture();
  const busy = await click(entry(1));
  assert.equal(busy.field.pack.recipeStart, null);
  assert.equal(machine(busy, crusher).job, 'Crush copper');
  assert.match(busy.console.notice, /batch/i);
  const held = await click(output);
  assert.equal(held.field.pack.outputHeld, 'Crushed copper');
  assert.equal(held.field.pack.carried, 2);
  assert.deepEqual(held.field.items, ready.field.items);
  const canceled = await press('Escape');
  assert.ok(canceled.console.open && !canceled.field.pack.moving);
  assert.equal(machine(canceled, crusher).output['Crushed copper'], 2);
  await capture();
  const first = await click(output, 'right');
  assert.equal(machine(first, crusher).output['Crushed copper'], 1);
  assert.equal(first.field.items['Crushed copper'], 1);
  const target = first.field.pack.slots.find(([, item]) => item === 'Crushed copper');
  assert.ok(target && target[0] < 10);
  await perform({op:'step', frames:2, pointer:output, left:true});
  await perform({op:'step', frames:2, pointer:row(9), left:true});
  await perform({op:'step', frames:2, pointer:row(target[0]), left:true});
  const collected = await step(2);
  assert.deepEqual(machine(collected, crusher).output, {});
  assert.equal(collected.field.items['Crushed copper'], 2);
  assert.equal(collected.field.pack.counts[target[0]], 2);
  assert.deepEqual((await click(output)).field.items, collected.field.items);
  await close();

  const hearth = await open('Hearth');
  await click(recipe);
  assert.equal(machine(await click(entry(0)), hearth).job, 'Smelt copper ore');
  await click(recipe);
  await capture();
  const selected = await click(entry(4));
  assert.equal(machine(selected, hearth).job, 'Smelt crushed copper');
  // Older steam checkpoints can still hold spare fuel before the first switch.
  assert.deepEqual(machine(selected, hearth).input, {});
  assert.equal(selected.field.items.Coal, collected.field.items.Coal + (machine(collected, hearth).input.Coal ?? 0));
  const coal = [0.84, 0.50];
  const oreSlot = selected.field.pack.slots.find(([, item]) => item === 'Crushed copper');
  assert.ok(oreSlot && oreSlot[0] < 10, 'expected crushed ore in the first pack row');
  const hoverOre = () => perform({op:'step',frames:3,pointer:row(oreSlot[0])});
  // Opening a recipe popup during Shift-drag transfers pointer ownership.
  // Releasing over the list and hovering another stack must not load it.
  const column = Array.from({ length: 10 }, (_, i) => i)
    .find(i => !selected.field.pack.slots.some(([slot]) => slot === i + 10));
  assert.notEqual(column, undefined, 'Expected an empty slot in the second row');
  const empty = [row(column)[0], small ? 0.50 : 0.475];
  await perform({ op: 'step', frames: 2, pointer: empty, keys: ['Shift'], left: true });
  const list = await perform({ op: 'step', frames: 2, pointer: recipe, keys: ['Shift'], left: true, right: true });
  assert.equal(list.field.pack.recipeStart, 0);
  await perform({ op: 'step', frames: 2, pointer: entry(1) });
  assert.equal((await press('R')).field.pack.recipeStart, null);
  const untouched = await hoverOre();
  assert.deepEqual(untouched.field.items, selected.field.items);
  assert.equal(machine(untouched, hearth).input['Crushed copper'] ?? 0, 0);
  const locked = await press('L');
  assert.ok(locked.field.pack.slots.find(([i]) => i === oreSlot[0])[2]);
  const rejected = await click([0.30, 0.13]);
  assert.deepEqual(rejected.field.items, selected.field.items);
  assert.equal(machine(rejected, hearth).input['Crushed copper'] ?? 0, 0);
  await capture();
  await hoverOre();
  assert.ok(!(await press('L')).field.pack.slots.find(([i]) => i === oreSlot[0])[2]);
  const loaded = await click([0.30, 0.13]);
  assert.equal(machine(loaded, hearth).input['Crushed copper'], 1);
  assert.equal(loaded.field.items['Crushed copper'], 1);
  const fuel = await click(coal);
  assert.equal(fuel.field.items.Coal, loaded.field.items.Coal - 1);
  assert.equal(machine(fuel, hearth).input.Coal, (machine(loaded, hearth).input.Coal ?? 0) + 1);
  const returned = await click(coal, 'right');
  assert.deepEqual(returned.field.items, loaded.field.items);
  await capture();
  const topUp = await click([0.84, 0.70]);
  assert.equal(machine(topUp, hearth).input['Crushed copper'], 2);
  assert.equal(topUp.field.items['Crushed copper'] ?? 0, 0);
  const blocked = await click([0.78, 0.76]);
  assert.match(blocked.console.notice, /pause/i);
  assert.deepEqual(machine(blocked, hearth).input, machine(topUp, hearth).input);
  const details = await click([0.88, 0.76]); // Recipes and retrofits
  assert.ok(details.console.open && !details.field.hud.packVisible);
  // The classic details panel is centered at a fixed logical size.
  const back = await click(small ? [0.142, 0.19] : [0.202, 0.213]);
  assert.ok(back.field.hud.packVisible);
  await close();

  const boiler = await open('Boiler');
  const more = await click(output);
  assert.equal(more.field.items.Coal, topUp.field.items.Coal - 1);
  assert.equal(machine(more, boiler).input.Coal, machine(ready, boiler).input.Coal + 1);
  await capture();
  await close();

  await open('Workbench');
  const tools = await press('W');
  assert.equal(tools.field.crafting.station, 'Workbench');
  assert.equal(tools.field.crafting.recipe, 'Stone pick');
  const pick = await press('1');
  assert.equal(pick.field.items['Stone pick'], (ready.field.items['Stone pick'] ?? 0) + 1);
  assert.equal(pick.field.items.Wood ?? 0, ready.field.items.Wood - 2);
  await close();
  console.log('Recipe dropdown, output cancellation and drag, protected locks, fuel, bounded top-up, active job and pick crafting passed.');
}, { layout: 1 });
