// Fund an empty workshop without awarding any studies or copper-trial credit.
// Build and operate the real line, comparing direct smelting with crushed ore.
import assert from 'node:assert/strict';
import { controls, small } from './field-kit.mjs';
import { checkpoint, industrial } from './progress/industrial.mjs';
import { connect, face, machine, place, shiftOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { step, perform, capture } = game;
  const { aim, press } = controls(game);
  await industrial(game, {
    Wood: 4, Stone: 18, Casing: 2, Gear: 2, Valve: 1, Pipe: 2,
    Coal: 9, Water: 4, Pail: 1, RawTin: 2, RawIron: 2,
  }, { earlyWorkshop: true });
  await place(game, 'Workbench', -4, 0, '1');
  const boiler = await place(game, 'Boiler', 4, -2, '3');
  await face(game, boiler);
  const fired = await press('C');
  assert.equal(fired.field.items.Coal, 1, fired.field.message);
  assert.equal(fired.field.items['Water (L)'] ?? 0, 0);
  const hearth = await place(game, 'Hearth', -4, 2, '2');
  const crusher = await place(game, 'Steam crusher', 4, 2, '4');
  const route = await connect(game, boiler, crusher, 'Steam pipe');
  assert.equal(route.sections, 2);
  assert.deepEqual(route.faces, ['South', 'North']);

  const header = [0.52, 0.078];
  const input = [0.30, 0.13];
  const row = i => [0.52, small ? 0.154 + i * 0.071 : 0.144 + i * 0.066];
  async function click(pointer) {
    await perform({ op: 'step', frames: 2, pointer, left: true });
    return step(2);
  }
  async function open(id) {
    await face(game, id);
    const opened = await press('I');
    assert.ok(opened.console.open && opened.console.id === id && opened.field.hud.packVisible);
  }
  async function choose(id, index, job, shot = false) {
    const menu = await click(header);
    let start = menu.field.pack.recipeStart;
    assert.notEqual(start, null, job);
    if (index === 9) {
      // The hearth has ten recipes and nine visible rows. Wheel down to the last.
      assert.equal(start, 0);
      await perform({ op: 'step', frames: 1, pointer: row(5), wheel: -1 });
      start = (await step(2)).field.pack.recipeStart;
      assert.equal(start, 1);
    }
    const pointer = row(index - start);
    if (shot) {
      await perform({ op: 'step', frames: 3, pointer });
      console.log(job, await capture());
    }
    const picked = await click(pointer);
    assert.equal(machine(picked, id).job, job, picked.console.notice);
    assert.equal(picked.field.pack.recipeStart, null);
  }
  async function collect(id, item, count) {
    const ready = await game.state();
    assert.deepEqual(machine(ready, id).output, { [item]: count }, machine(ready, id).status);
    const taken = await shiftOutput(game);
    assert.deepEqual(machine(taken, id).output, {});
    assert.equal(taken.field.items[item], (ready.field.items[item] ?? 0) + count);
    console.log(item, '+', count, 'at frame', taken.frame);
  }

  await open(crusher);
  await choose(crusher, 3, 'Crush iron', true);
  assert.deepEqual(machine(await click(input), crusher).input, { 'Iron ore': 1 });
  await press('Escape');

  // One coal has enough credit for all six smelts.
  await open(hearth);
  for (const [index, metal] of [[2, 'Iron'], [1, 'Tin']]) {
    await choose(hearth, index, 'Smelt ' + metal.toLowerCase());
    const ore = metal + ' ore';
    assert.equal(machine(await click(input), hearth).input[ore], 1);
    if (metal === 'Iron') await click([0.84, 0.50]);
    await step(300);
    await collect(hearth, metal, 1);
  }
  await press('Escape');
  let s = await aim(4, 1.35, 0);
  for (let i = 0; !machine(s, crusher).running && i < 25; i++) s = await step(300);
  assert.ok(machine(s, crusher).running, machine(s, crusher).status);
  assert.match(s.field.objective, /Steam crusher.*Finish this batch, then choose Crush copper/);
  console.log('Working steam ports', await capture());
  await step(600);

  for (const metal of ['Iron', 'Tin']) {
    const pieces = 'Crushed ' + metal.toLowerCase();
    await open(crusher);
    await collect(crusher, pieces, 2);
    if (metal === 'Iron') {
      // Crush the second ore while the first two pieces smelt.
      await choose(crusher, 2, 'Crush tin');
      assert.deepEqual(machine(await click(input), crusher).input, { 'Tin ore': 1 });
    }
    await press('Escape');
    await open(hearth);
    await choose(hearth, metal === 'Iron' ? 9 : 8, 'Smelt ' + pieces.toLowerCase(), metal === 'Iron');
    for (const n of [1, 2]) assert.equal(machine(await click(input), hearth).input[pieces], n);
    await step(600);
    await collect(hearth, metal, 2);
    const closed = await press('Escape');
    assert.equal(closed.field.items[metal], 3);
    // A single matching copper half would also change this goal to 1/2.
    assert.match(closed.field.objective, /Mine copper ore\. Save one/);
  }

  const saved = await checkpoint(game, 'F6');
  const loaded = await checkpoint(game, 'F9');
  assert.deepEqual(loaded.field.items, saved.field.items);
  assert.deepEqual(loaded.field.items, { 'Water pail': 1, Iron: 3, Tin: 3 });
  assert.equal(machine(loaded, crusher).produced, 4);
  assert.equal(machine(loaded, hearth).produced, 6);
  assert.match(loaded.field.objective, /Mine copper ore\. Save one/);
  console.log('Both ores passed. Raw yielded one, crushed yielded two, copper trial still pending.', game.sha256);
}, { layout: 0, lowGraphics: true });
