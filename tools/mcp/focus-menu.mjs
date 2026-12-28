// Exercise both focus policies via virtual input. Never change desktop focus.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { controls } from './field-kit.mjs';
import { face, machine, place } from './progress/kit.mjs';
import { industrial } from './progress/industrial.mjs';
import { withGame } from './session.mjs';

let settingsFrom;
await withGame(async game => {
  const { step, perform, capture } = game;
  const { aim, press } = controls(game);
  const background = frames => perform({ op: 'step', frames, background: true, keys: ['W', 'Shift', 'Tab'] });
  const small = process.env.SOLFALL_MCP_SMALL === '1';
  const [w, h] = small ? [800, 500] : [960, 540];
  const start = await industrial(game);
  assert.ok(start.pauseOnFocusLoss && start.hidden && !start.background);
  await aim(0, 40, -4);
  const swing = await perform({ op: 'step', frames: 1, pointer: [0.5, 0.5], left: true });
  assert.ok(swing.field.swing);
  assert.equal(swing.field.sound, null);
  await step(3);
  const hearth = await place(game, 'Hearth', -4, 0, '2');
  await face(game, hearth);
  await press('C');
  const panel = await press('I');
  assert.ok(panel.console.open && machine(panel, hearth).running);
  const away = await background(45);
  assert.ok(away.background && away.paused && !away.console.open && !away.pack);
  assert.deepEqual(away.feet, panel.feet);
  assert.equal(away.field.ticks, panel.field.ticks);
  const back = await step(4);
  assert.ok(!back.background && back.paused);
  const pointer = [0.6 * (40 + 160) / w, 0.5 + 0.6 * (752 - 392) / h];
  await perform({ op: 'step', frames: 2, pointer, left: true });
  const toggled = await step(3);
  assert.ok(toggled.paused && !toggled.pauseOnFocusLoss);
  await capture();
  assert.ok(!(await press('Escape')).paused);
  assert.notDeepEqual((await step(6, ['W'])).feet, back.feet);
  await step(3);
  await face(game, hearth);
  const again = await press('I');
  assert.ok(again.console.open);
  const running = await background(60);
  assert.ok(running.background && !running.paused && running.console.open && !running.pack);
  assert.ok(running.field.ticks > again.field.ticks);
  assert.ok(machine(running, hearth).progress > machine(again, hearth).progress);
  assert.deepEqual(running.feet, again.feet);
  const active = await step(3);
  assert.ok(!active.background && !active.paused && active.console.open);
  await capture();
  const closed = await press('Escape');
  assert.ok(!closed.console.open && !closed.paused);
  assert.notDeepEqual((await step(6, ['W'])).feet, closed.feet);
  await step(3);
  const paused = await press('Escape');
  assert.ok(paused.paused);
  assert.equal((await background(30)).field.ticks, paused.field.ticks);
  // Manual pause must survive mouse events arriving after focus is lost.
  // Check both a menu opener and Resume, then reuse the exact hit point
  // while focused so a stale coordinate cannot silently pass the test.
  const resume = [0.6 * (40 + 292) / w, 0.5 + 0.6 * (207 - 392) / h];
  const bindings = [0.6 * (40 + 424) / w, 0.5 + 0.6 * (356 - 392) / h];
  for (const pointer of [resume, bindings]) {
    await perform({ op: 'step', frames: 2, background: true, pointer });
    const click = await perform({ op: 'step', frames: 3, background: true, pointer, left: true });
    assert.ok(click.background && click.paused && !click.controlsMenu);
    assert.equal(click.field.ticks, paused.field.ticks);
  }
  assert.ok((await step(4)).paused);
  await perform({ op: 'step', frames: 2, pointer: resume });
  await perform({ op: 'step', frames: 2, pointer: resume, left: true });
  const resumed = await step(6);
  assert.ok(!resumed.paused && resumed.field.ticks > paused.field.ticks);
  settingsFrom = join(game.cwd, 'saves', 'settings.sav');
}, { layout: 0 });

await withGame(async game => {
  const fresh = await game.step(12);
  assert.ok(fresh.hidden && !fresh.pauseOnFocusLoss && !fresh.paused);
  assert.deepEqual(fresh.field.items, {});
  console.log('Both focus policies, movement, manual pause, settings restart and silent air swing passed.');
}, { layout: 0, settingsFrom });
