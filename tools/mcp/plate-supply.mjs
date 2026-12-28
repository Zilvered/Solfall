// Synthetic LV unlocks and parts, then only virtual controls in a fresh test valley.
// MCP exposes the simulation's status. Review the UI wording in the named captures.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { controls } from './field-kit.mjs';
import { industrial, installMachine } from './progress/industrial.mjs';
import { connect, face, machine, shiftOutput } from './progress/kit.mjs';
import { withGame } from './session.mjs';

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
  const start = await industrial(game, { Pail: 1, Water: 4, SteelPlate: 4, Steel: 1 });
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
  assert.ok(!(await press('Escape')).console.open);
  console.log('Bender supply faults, repair and one collected plate passed', game.sha256, game.cwd);
}, { layout: 0, lowGraphics: true });
