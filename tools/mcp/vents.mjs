// Use the unedited workshop saves from steam.mjs. Never open a personal profile.
import assert from 'node:assert/strict';
import { constants, copyFileSync, mkdirSync, realpathSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { controls } from './field-kit.mjs';
import { face, machine, place, takeOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const source = process.env.SOLFALL_CRUSHER_SAVE;
assert.ok(source, 'Set SOLFALL_CRUSHER_SAVE to manual-1.sav from steam.mjs');
const fixture = realpathSync(source);
assert.match(fixture, /[\\/]captures[\\/]mcp-[^\\/]+[\\/]saves[\\/]manual-1\.sav$/i);
const shop = s => s.field.workshop;
if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';

async function replay(slot, test) {
  const path = realpathSync(join(dirname(fixture), 'manual-' + slot + '.sav'));
  assert.equal(dirname(path), dirname(fixture));
  await withGame(async game => {
    const { press } = controls(game);
    async function checkpoint(key) {
      let s = await press(key);
      for (let i = 0; s.saves.busy && i < 120; i++) s = await game.step(1);
      assert.ok(!s.saves.busy && !s.saves.recovery, s.field.message);
      assert.match(s.field.message, key === 'F6' ? /Saved Slot 1/ : /Loaded Slot 1/);
      return s;
    }
    const fresh = await game.step(30);
    assert.ok(fresh.low && fresh.hidden && fresh.saves.slot === 1);
    const saves = join(game.cwd, 'saves');
    mkdirSync(saves, { recursive: true });
    copyFileSync(path, join(saves, 'manual-1.sav'), constants.COPYFILE_EXCL);
    await test(game, await checkpoint('F9'), checkpoint);
  }, { layout: 1 });
}

await replay(3, async (game, start, checkpoint) => {
  const { press, aim } = controls(game);
  const { step, capture } = game;
  assert.equal(shop(start).stations.length, 0);
  const bench = await place(game, 'Workbench', 4, 2, '1');
  await face(game, bench);
  assert.equal((await press('C')).field.items.Plank, 4);
  await aim(-5.3, 0, 0);
  await press('H');
  await press('PageUp');
  await press('PageUp');
  const base = await press('E');
  assert.equal(base.site.count, 1, base.field.message);
  await press('H');
  const hearth = await place(game, 'Hearth', -4, 0, '2');
  await face(game, hearth);
  await press('C');
  const started = await step(90);
  assert.ok(machine(started, hearth).running);

  // The inside edge of a raised bay supports a low ceiling over the chimney.
  await aim(-5, 1.91, 0);
  await press('H');
  const quote = await press('2');
  assert.match(quote.site.instructions, /Blocks Hearth.*vent/);
  await capture();
  const covered = await press('E');
  assert.equal(covered.site.count, 2, covered.field.message);
  assert.equal(machine(covered, hearth).status, 'Vent blocked');
  await press('H');
  await face(game, hearth);
  const blocked = machine(await step(320), hearth);
  assert.deepEqual(blocked, machine(covered, hearth));
  assert.ok(blocked.progress > 0 && !blocked.running);
  await capture();
  await checkpoint('F6');
  assert.deepEqual(machine(await checkpoint('F9'), hearth), blocked);
  await aim(-4, 1.82, 0);
  await press('H');
  const open = await press('Q');
  assert.equal(open.site.count, 1, open.field.message);
  assert.match(open.field.message, /Vent clear/);
  assert.deepEqual(open.field.items, started.field.items);
  await press('H');
  const running = machine(await face(game, hearth), hearth);
  assert.ok(running.running);
  await capture();
  const finished = machine(await step(Math.ceil((1 - running.progress) * 5 * 60) + 4), hearth);
  assert.equal(finished.output.Copper, 1);
  assert.equal(finished.input['Copper ore'], 63);
  assert.equal((await takeOutput(game, hearth)).field.items.Copper, 1);

  // Reverse the order. The vent warning should follow the preview without
  // buying a machine until the player actually confirms the placement.
  await press('K');
  await aim(-5, 1.91, 0);
  await press('H');
  await press('2');
  const ceiling = await press('E');
  assert.equal(ceiling.site.count, 2);
  await press('H');
  await aim(-4, 0, 0);
  await press('B');
  const under = await press('2');
  assert.match(shop(under).ventWarning, /Chimney blocked/);
  assert.deepEqual(under.field.items, ceiling.field.items);
  await capture();
  assert.equal(shop(await aim(-4, 0, 2)).ventWarning, null);
  await aim(-4, 0, 0);
  const installed = await press('E');
  assert.equal(shop(installed).ventWarning, null);
  assert.equal(shop(installed).stations.at(-1).status, 'Vent blocked');
  console.log('Hearth stopped at', blocked.progress, 'and recovered one ingot after reload.');
});

await replay(1, async (game, start) => {
  const { press, aim } = controls(game);
  const { step, capture } = game;
  const find = kind => shop(start).stations.find(s => s.kind === kind).id;
  const boiler = find('Boiler');
  await face(game, find('Workbench'));
  assert.equal((await press('C')).field.items.Plank, 4);
  await face(game, find('Steam crusher'));
  assert.equal(shop(await press('K')).links, 0);
  await aim(4, 0, 0);
  await press('H');
  assert.equal((await press('E')).site.count, 1);
  await press('H');
  const id = await place(game, 'Steam crusher', 4, 0, '4', 'F');
  await face(game, boiler);
  await press('X');
  await face(game, id);
  assert.equal(shop(await press('E')).links, 1);
  await press('C');
  assert.ok(machine(await step(50), id).running);

  // Sight the exposed west edge of the foundation. The crusher faces east.
  await aim(3.025, 0, 0);
  await press('H');
  await press('9');
  await press('F');
  await press('F');
  const quote = await press('F');
  assert.match(quote.site.instructions, /Blocks Steam crusher.*vent/);
  await capture();
  const covered = await press('E');
  assert.equal(covered.site.count, 2, covered.field.message);
  assert.equal(machine(covered, id).status, 'Vent blocked');
  await press('H');
  assert.equal(shop(await aim(4, 1.4, 0)).target, id);
  await capture();
  await step(320);
  const stalled = await step(320);
  assert.deepEqual(machine(stalled, id), machine(covered, id));
  assert.ok(!machine(stalled, boiler).running);
  await aim(3, 0.8, 0);
  await press('H');
  const unblocked = await press('Q');
  assert.match(unblocked.field.message, /Vent clear/);
  await press('H');
  const again = machine(await face(game, id), id);
  assert.ok(again.running);
  await capture();
  const end = machine(await step(Math.ceil((1 - again.progress) * 10 * 60) + 6), id);
  assert.equal(end.output['Crushed copper'], 2);
  assert.equal(end.input['Copper ore'], machine(stalled, id).input['Copper ore'] - 1);
  console.log('Rear exhaust blocked at', machine(stalled, id).progress, 'and recovered one pair.');
});
