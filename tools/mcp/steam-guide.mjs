// Synthetic starting materials only. See first-batch.mjs for the full ore-to-steam route.
// Place, craft, track water and operate the boiler through normal player controls.
import assert from 'node:assert/strict';
import { controls, packSlot } from './field-kit.mjs';
import { industrial } from './progress/industrial.mjs';
import { connect, craft, face, machine, place } from './progress/kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { step, perform, capture } = game;
  const { press, aim } = controls(game);
  const start = await industrial(game, {
    Pick: 1, Wood: 4, Stone: 18, Iron: 3, Coal: 1,
    Casing: 2, Valve: 1, Gear: 2, Pipe: 4,
  }, { earlyWorkshop: true });
  assert.ok(start.hidden && start.low && !start.smooth);

  async function page(title, action) {
    const { guide } = await press('J');
    assert.ok(guide.open && guide.chapter === 'Workshop' && !guide.done);
    assert.equal(guide.selected, guide.goal);
    assert.equal(guide.title, title, guide.action);
    assert.match(guide.action, action);
    return guide;
  }

  async function click(pointer, button = 'left') {
    await perform({ op: 'step', frames: 2, pointer, [button]: true });
    return step(2);
  }

  async function lockCoal(locked) {
    const slot = (await press('Tab')).field.pack.slots.find(([, item]) => item === 'Coal');
    assert.ok(slot && slot[2] !== locked, 'Expected a single coal stack');
    await perform({ op: 'step', frames: 3, pointer: packSlot(slot[0]) });
    const after = (await press('L')).field.pack.slots;
    assert.equal(after.find(([i]) => i === slot[0])[2], locked);
    await press('Escape');
  }

  const bench = await place(game, 'Workbench', -4, 0, '1');
  await place(game, 'Hearth', -4, 2, '2');
  const boiler = await place(game, 'Boiler', 4, -2, '3');
  async function openBoiler() {
    await face(game, boiler);
    const opened = await click([0.5, 0.5], 'right');
    assert.ok(opened.console.open && opened.console.tab === 'Station');
  }

  // Following a task gives advice. Only an explicit Track should display a compass.
  await page('Water pail', /craft Water pail/);
  await press('Escape');
  await face(game, bench);
  await craft(game, 'Water pail');
  const empty = await page('Water pail', /Left-click river water/);
  assert.equal(empty.preview.name, 'River water');
  await capture();
  const follow = (await press('T')).guide;
  assert.match(follow.following, /J then Enter/);
  assert.ok(!follow.visible && !follow.tracked);
  await press('R');
  await page('Water pail', /Left-click river water/);
  const pin = (await press('Enter')).guide;
  assert.ok(pin.tracked && pin.visible && !pin.following);
  await step(120, ['Shift', 'D']);
  const bank = (await step(18)).guide.route;
  assert.ok(bank.meters < 6 && bank.meters < pin.route.meters, JSON.stringify(bank));
  const aimed = await aim(...bank.position);
  assert.ok(aimed.guide.aimed && aimed.guide.route.name === 'River water');
  await capture();
  assert.equal((await click([0.5, 0.5])).field.items['Water (L)'], 4);

  const dry = await page('Boiler', /Add 1 litre/);
  assert.equal(dry.preview.name, 'Boiler #' + boiler);
  await capture();
  assert.equal((await press('T')).guide.tracked, false);
  await press('R');
  await lockCoal(true);
  await openBoiler();
  const poured = await click([0.28, 0.13]);
  assert.equal(poured.field.items['Water (L)'], 3);
  assert.equal(machine(poured, boiler).status, 'Boiler needs fuel');
  await press('Escape');
  await page('Boiler', /Unlock some fuel/);
  await capture();
  await press('Escape');
  await lockCoal(false);
  await page('Boiler', /click Coal/);
  await press('Escape');
  await openBoiler();
  await click([0.75, 0.13]);
  const fired = await step(6);
  assert.equal(fired.field.items.Coal ?? 0, 0);
  assert.match(machine(fired, boiler).status, /warming/i);
  assert.ok(machine(fired, boiler).progress > 0);
  await capture();
  await press('Escape');
  await page('Steam crusher', /B then 4/);
  await press('Escape');
  const crusher = await place(game, 'Steam crusher', 4, 2, '4');
  const missing = await step(6);
  assert.match(missing.field.objective, /X at the boiler.*E at the crusher/);
  await capture();
  // Verify the quiet objective too, with the detailed guide switched off.
  await page('Steam pipe', /X at the boiler/);
  assert.equal((await press('Backspace')).guide.following, null);
  await press('Escape');
  const quiet = await step(6);
  assert.ok(quiet.tutorial && !quiet.guide.following && !quiet.guide.tracked);
  assert.equal(quiet.field.objective, missing.field.objective);
  await capture();
  await connect(game, boiler, crusher, 'Steam pipe');
  const linked = await step(6);
  // Unlike first-batch, this workshop has no reserved copper ore.
  assert.equal(linked.field.items['Copper ore'] ?? 0, 0);
  assert.match(linked.field.objective, /Mine copper ore\. Save one/i);
  await capture();
  const trial = await page('Double copper', /Mine copper ore\. Save one/i);
  assert.equal(trial.preview.name, 'Copper ore');
  console.log('Steam guide passed. Pail, river, water, coal, ignition and crusher connection.', linked.frame);
}, { layout: 0, lowGraphics: true });
