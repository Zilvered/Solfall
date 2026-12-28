// Temporary playtest setup. The game creates every item and writes every save.
import assert from 'node:assert/strict';
import { statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { controls, stockWorkshop } from './field-kit.mjs';
import { craft, steamParts, takeOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const layout = 1;
await withGame(async game => {
  const { press, aim } = controls(game);
  const { step, state, capture } = game;
  const report = { sha256: game.sha256, layout };
  const stock = await stockWorkshop(game, layout);
  assert.ok(stock.saves, 'Build the station and save integration with dev-mcp');

  async function save(slot) {
    let s = await state();
    for (let i = 0; i < 4 && s.saves.slot !== slot; i++) s = await press('F7');
    assert.equal(s.saves.slot, slot);
    const count = s.saves.saved;
    s = await press('F6');
    for (let i = 0; i < 120 && s.saves.busy; i++) s = await step(1);
    assert.ok(!s.saves.busy && s.saves.saved === count + 1, JSON.stringify(s.saves));
    const path = join(game.cwd, 'saves', `manual-${slot}.sav`);
    const file = statSync(path, { throwIfNoEntry: false });
    assert.ok(file?.isFile() && file.size > 0, `Missing or empty workshop save: ${path}`);
    report['slot' + slot] = s;
    console.log('Saved slot', slot, 'at frame', s.frame);
  }

  const machine = (s, id) => s.field.workshop.stations.find(m => m.id === id);
  async function face(id) {
    const [x, y, z] = machine(await state(), id).pose[0];
    const s = await aim(x, y + 0.8, z);
    assert.equal(s.field.workshop.target, id, s.field.workshop.instructions);
  }
  async function place(x, z, key, kind) {
    await aim(x, 0, z);
    await press('B');
    const plan = await press(key);
    assert.equal(plan.field.workshop.building, kind);
    const built = await press('C');
    const m = built.field.workshop.stations.find(m => m.pose[0][0] === x && m.pose[0][2] === z);
    assert.equal(m?.kind, kind, JSON.stringify(built.field));
    await face(m.id);
    return m.id;
  }
  async function waitForOutput(id, item, count, seconds, interval = 5) {
    let s = await state();
    for (let elapsed = 0; (machine(s, id).output[item] ?? 0) < count; elapsed += interval) {
      if (elapsed >= seconds + 5) {
        assert.fail(`Expected ${count} ${item}. ${JSON.stringify(machine(s, id))}`);
      }
      s = await step(interval * 60);
    }
    return s;
  }
  async function collectAndUnload(id, item, count, seconds, interval) {
    await face(id);
    await waitForOutput(id, item, count, seconds, interval);
    const s = await takeOutput(game, id);
    assert.equal(s.field.items[item], count, JSON.stringify(s.field));
    await press('U');
  }

  await save(3);
  const bench = stock.field.workshop.stations.find(m => m.kind === 'Workbench').id;
  // Leave enough wood in Slot 1 to make another pick after paying for the bench planks.
  await step(23, ['S']);
  await aim(-3.7, 0.16, 4.4);
  assert.equal((await press('C')).field.items.Wood, stock.field.items.Wood + 4);
  await press('R');
  const hearth = await place(-4, 2, '2', 'Hearth');
  await press('C');
  const kiln = await place(4, 2, '2', 'Hearth');
  await press('Next');
  await press('C');
  const pair = await step(25);
  assert.ok(machine(pair, hearth).running && machine(pair, kiln).running);
  await save(2);
  await capture();

  // Copper continues to smelt while the second hearth makes tin and iron.
  await collectAndUnload(kiln, 'Tin', 4, 20);
  await press('Next');
  await press('C');
  await collectAndUnload(kiln, 'Iron', 3, 15);
  await face(bench);
  await press('Next');
  await press('Next');
  assert.equal((await press('C')).field.items['Water pail'], 1);
  await press('R');
  await step(115, ['Shift', 'D']);
  await aim(18, -0.45, 0);
  assert.equal((await press('C')).field.items['Water (L)'], 4);
  await press('R');
  // Save latency can shift this running hearth close to its thirteenth smelt.
  await collectAndUnload(hearth, 'Copper', 12, 60, 1);

  await face(bench);
  await press('Next');
  for (let i = 0; i < 4; i++) await press('C');
  assert.equal((await state()).field.items['Bronze blend'], 16);
  await face(hearth);
  for (let i = 0; i < 3; i++) await press('Next');
  await press('C');
  await waitForOutput(hearth, 'Bronze', 16, 80);
  assert.equal((await takeOutput(game, hearth)).field.items.Bronze, 16);
  // Leave the hearth ready for the crusher's output when the player loads slot 1.
  assert.equal(machine(await press('Next'), hearth).job, 'Smelt crushed copper');
  await steamParts(game, bench);
  await craft(game, 'Bronze pipe', 1, 4);
  await face(kiln);
  await press('B');
  await press('3');
  assert.equal(machine(await press('C'), kiln).kind, 'Boiler');
  await face(kiln);
  await press('C');
  const crusher = await place(4, 0, '4', 'Steam crusher');
  const loaded = await press('C');
  const ore = machine(loaded, crusher).input['Copper ore'];
  assert.equal(ore, 52);
  await face(kiln);
  await press('X');
  await face(crusher);
  const connected = await press('C');
  assert.equal(connected.field.workshop.links, 1);
  assert.equal(connected.field.items['Bronze pipe'], 3);
  const crushed = await waitForOutput(crusher, 'Crushed copper', 2, 130);
  assert.equal(machine(crushed, crusher).input['Copper ore'], ore - 1);
  await save(1);
  await capture();

  assert.equal((await takeOutput(game, crusher)).field.items['Crushed copper'], 2);
  assert.equal((await press('U')).field.items['Copper ore'], ore - 1);
  await face(hearth);
  await press('C');
  await waitForOutput(hearth, 'Copper', 2, 10);
  report.end = await takeOutput(game, hearth);
  assert.equal(report.end.field.items.Copper, 2);
  assert.equal(report.end.field.items['Copper ore'], ore - 1);
  await capture();
  writeFileSync(join(game.cwd, 'steam.json'), JSON.stringify(report, null, 2));
  console.log('One ore yielded two ingots. Manual slots 1–3 are in this run’s saves folder.');
}, { layout });
