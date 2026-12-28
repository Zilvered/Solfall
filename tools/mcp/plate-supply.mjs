// Synthetic LV unlocks and parts, then only virtual controls in a fresh test valley.
// MCP exposes the simulation's status. Review the UI wording in the named captures.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { controls } from './field-kit.mjs';
import { checkpoint, industrial, installMachine } from './progress/industrial.mjs';
import { connect, face, machine, shiftOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

const demo = process.argv.includes('--first-plate-demo');
process.env.SOLFALL_MCP_SMALL = '1';
delete process.env.SOLFALL_MCP_720;

await withGame(async game => {
  const { press } = controls(game);
  async function shot(label) {
    await game.step(3);
    const file = await game.capture();
    const png = readFileSync(file);
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [800, 500]);
    console.log(label, file);
  }

  // Both LV machines cost two existing plates each. Leave exactly one ingot for the test.
  const start = await industrial(game, { Pail: 1, Water: 4, SteelPlate: 4, Steel: 1 }, { demo });
  assert.ok(start.hidden && start.low);
  await installMachine(game, 'Workbench', -4, 0);
  const boiler = await installMachine(game, 'Boiler', 0, 4);
  const turbine = await installMachine(game, 'LV turbine', 4, 4);
  const bender = await installMachine(game, 'LV bender', 4, -2);
  const pressState = s => machine(s, bender);

  async function panel() {
    const opened = await press('I');
    assert.ok(opened.console.open && !opened.paused);
    assert.equal(opened.console.id, bender);
    assert.equal(opened.console.tab, 'Station');
    return opened;
  }

  const bare = await face(game, bender);
  assert.equal(bare.field.items['Steel plate'] ?? 0, 0);
  await panel();
  const loaded = pressState(await press('G'));
  assert.equal(loaded.job, 'Press plate');
  assert.deepEqual(loaded.input, { Steel: 1 });
  assert.match(loaded.status, /needs LV cable/);
  await shot('No cable - panel');
  await press('Escape');

  await connect(game, turbine, bender, 'LV cable');
  await face(game, bender);
  assert.match(pressState(await panel()).status, /turbine needs Steam pipe/);
  await shot('No steam pipe - panel');
  await press('Escape');

  await connect(game, boiler, turbine, 'Steam pipe');
  const dry = await face(game, bender);
  assert.equal(pressState(dry).status, 'Boiler needs water');
  assert.equal(pressState(dry).progress, 0);
  await face(game, boiler);
  let s = await press('C');
  assert.match(pressState(s).status, /Boiler warming/);
  // Sample every five simulated seconds so a ten-second job cannot finish unseen.
  for (let n = 0; n < 26 && !pressState(s).running; n++) s = await game.step(300);
  assert.ok(pressState(s).running, pressState(s).status);
  assert.ok(machine(s, turbine).running && machine(s, boiler).running);
  const remaining = Math.round((0.46 - pressState(s).progress) * 600);
  if (remaining > 0) await game.step(remaining);
  await face(game, turbine);
  const stopped = await press('P');
  assert.ok(machine(stopped, turbine).paused);
  const held = pressState(stopped).progress;
  assert.ok(held >= 0.44 && held <= 0.54, 'Interrupt a plate roughly halfway through the cycle');

  const aimed = await face(game, bender);
  assert.match(pressState(aimed).status, /turbine paused/);
  await shot('Paused turbine - aimed bender');
  await panel();
  const waiting = pressState(await game.step(60));
  assert.ok(!waiting.running && !waiting.paused);
  assert.equal(waiting.progress, held);
  assert.equal(waiting.produced, 0);
  await shot('Paused turbine - panel');
  await press('Escape');

  if (demo) {
    // Finish behind two different screens, staying away longer than the
    // eight-second notice. Return to this stalled press between attempts.
    await checkpoint(game, 'F6');
    for (const away of ['Build', 'Background']) {
      if (away === 'Background') {
        assert.ok((await press('Escape')).paused);
        const pointer = [0.6 * 200 / 800, 0.5 + 0.6 * 360 / 500];
        await game.perform({ op: 'step', frames: 2, pointer, left: true });
        assert.equal((await game.step(3)).pauseOnFocusLoss, false);
        assert.ok(!(await press('Escape')).paused);
      }
      await face(game, turbine);
      assert.ok(!machine(await press('P'), turbine).paused);
      if (away === 'Build') assert.ok((await press('B')).field.workshop.buildMenu);
      for (let i = 0; i < 3; ++i) {
        const state = await game.perform({ op: 'step', frames: 300, background: away === 'Background' });
        assert.ok(away === 'Build' ? state.field.workshop.buildMenu : state.background);
        assert.doesNotMatch(state.field.message, /Demo complete/);
        if (i === 2) assert.equal(pressState(state).produced, 1);
      }
      const returned = away === 'Build' ? await press('Escape') : await game.step(3);
      assert.match(returned.field.message, /Demo complete/);
      const again = await checkpoint(game, 'F9');
      assert.equal(pressState(again).produced, 0);
      assert.ok(machine(again, turbine).paused);
      console.log('Completion deferred until return from', away);
    }
  }

  await face(game, turbine);
  assert.ok(!machine(await press('P'), turbine).paused);
  await face(game, bender);
  const resumed = pressState(await panel());
  assert.ok(resumed.running && resumed.progress > held, resumed.status);
  await shot('Supply restored - live panel');
  const done = pressState(await game.step(600));
  assert.equal(done.produced, 1);
  assert.deepEqual(done.input, {});
  assert.deepEqual(done.output, { 'Steel plate': 1 });
  const collected = await shiftOutput(game);
  assert.equal(collected.field.items['Steel plate'], 1);
  assert.equal(collected.field.items.Steel ?? 0, 0);
  assert.deepEqual(pressState(collected).output, {});
  const back = await press('Escape');
  assert.ok(!back.console.open);
  if (demo) {
    assert.match(back.field.message, /Demo complete/);
    await shot('Demo first plate');
    const end = (await press('J')).guide;
    assert.equal(end.chapter, 'Industry');
    assert.equal(end.goal, 4);
    assert.ok(end.done && end.title === 'Electric plate');
    assert.match(end.action, /stays open/);
    await shot('Guide stays on the trial');
    await press('Escape');
    const bench = await installMachine(game, 'Research bench', -4, -4);
    await face(game, bench);
    const opened = await press('I');
    assert.equal(opened.console.tab, 'Station');
    assert.equal((await press('5')).console.tab, 'Station');
    assert.equal((await press('4')).console.tab, 'Research');
    await shot('Demo studies');
    await press('Escape');
    const before = await checkpoint(game, 'F6');
    const after = await checkpoint(game, 'F9');
    assert.equal(after.saves.restores, before.saves.restores + 1);
    assert.equal(after.field.items['Steel plate'], 1);
    assert.equal(pressState(after).produced, 1);
    assert.equal(machine(after, bench).kind, 'Research bench');
    assert.doesNotMatch((await game.step(18)).field.message, /Demo complete/);
    assert.equal((await press('J')).guide.goal, 4);
    await press('Escape');
    await installMachine(game, 'Storage crate', 0, -2);
    const expanded = await press('J');
    assert.equal(expanded.guide.goal, 4);
    assert.equal(expanded.field.workshop.stations.length, 6);
    assert.equal(expanded.field.workshop.links, 2);
    assert.doesNotMatch(expanded.field.message, /Demo complete/);
    await shot('Building after the trial');
  }
  console.log('Bender supply faults, repair and one collected plate passed', game.sha256, game.cwd);
}, { layout: 0, lowGraphics: true });
