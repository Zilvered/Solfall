// Real hidden Bevy input on an isolated, research-unlocked LV test save.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { checkpoint, industrial, installMachine, selectMachine } from './progress/industrial.mjs';
import { machine } from './progress/kit.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { aim, press } = controls(game);
  const { step, capture, perform } = game;
  const shop = s => s.field.workshop;
  const stock = s => s.field.items['Belt section'];
  const point = async (x, y, z) => { await aim(x, y, z); return step(2); };
  const belt = () => selectMachine(game, 'Conveyor');
  const initial = await industrial(game);

  // Building sees a distant station, but ordinary interaction remains local.
  const far = await installMachine(game, 'Workbench', -12, 0);
  await point(-12, 0.75, 0);
  assert.ok(!(await press('I')).console.open);
  assert.equal(shop(await press('M')).moving, far);
  await point(-10, 0, 2);
  assert.deepEqual(machine(await press('E'), far).pose[0], [-10, 0, 2]);
  await point(-10, 0.75, 2);
  assert.equal(shop(await press('K')).stations.length, 0);

  // Reject a manual crate before consuming either stock or a post.
  await installMachine(game, 'Storage crate', -4, 0);
  await belt();
  await point(-4, 0.7, 0);
  const manual = await press('E');
  assert.equal(shop(manual).source, null);
  assert.match(shop(manual).instructions, /No conveyor port/);
  assert.equal(stock(manual), stock(initial));
  await press('Escape');
  await press('K');

  const src = await installMachine(game, 'Industrial storage', -4, -2);
  const dst = await installMachine(game, 'Industrial storage', -8, 4);
  await point(-4, 0.7, -2);
  const loaded = await press('C');
  assert.ok(machine(loaded, src).output.Wood > 0, loaded.field.message);
  assert.deepEqual(machine(await press('Z'), src).output, machine(loaded, src).output);
  assert.equal(shop(await press('X')).source, src);
  await point(-8, 0.7, 4);
  const refused = await press('E');
  assert.equal(shop(refused).links, 0);
  assert.match(shop(refused).instructions, /B · Conveyor/);
  assert.doesNotMatch(shop(refused).instructions, /E Connect/);
  await press('Escape');

  // Hold left from the outlet across a rounded bend. No endpoint or new
  // span is bought until release. Capture the ghost and the actual deck.
  await belt();
  await point(-4, 0.74, -2);
  const held = (frames, keys = [], mouse = [0, 0]) =>
    perform({ op: 'step', frames, keys, mouse, left: true, pointer: [0.5, 0.5] });
  const down = await held(2);
  assert.equal(shop(down).source, src);
  const drag = controls({ state: game.state, step: held });
  await drag.aim(-8, 0, 0);
  const preview = await held(3);
  assert.equal(shop(preview).links, 0);
  assert.equal(stock(preview), stock(loaded));
  assert.match(shop(preview).instructions, /Continue with post/);
  await capture();
  const half = await step(3);
  const post = shop(half).source;
  assert.equal(machine(half, post).kind, 'Conveyor');
  assert.deepEqual(machine(half, post).pose[0], [-8, 0, 0]);
  assert.equal(shop(half).links, 1);
  assert.equal(stock(half), stock(loaded) - shop(half).routes[0].sections - 1);
  await press('Escape');
  await checkpoint(game, 'F6');
  const resumed = await checkpoint(game, 'F9');
  assert.equal(shop(resumed).links, 1);
  assert.equal(stock(resumed), stock(half));
  assert.equal(shop(resumed).source, null);

  // Build backwards from the receiving port. The original direction of
  // the first span and its in-flight cargo must remain intact.
  await belt();
  assert.ok(shop(await press('F')).beltReverse);
  await point(-8, 0.7, 4);
  assert.equal(shop(await press('E')).source, dst);
  const next = await point(-8, 0.74, 0);
  assert.match(shop(next).instructions, /Join port/);
  await capture();
  const joined = await press('E');
  assert.deepEqual(shop(joined).routes.map(r => [r.from, r.to]), [[src, post], [post, dst]]);
  await press('Escape');
  await point(-6, 0.74, 0);
  const running = await step(360);
  assert.ok(machine(running, dst).output.Wood >= 1, JSON.stringify(shop(running).routes));
  await capture();
  for (const [x, z] of [[-8, 4], [-8, 0], [-4, -2]]) {
    await point(x, 0.7, z);
    await press('K');
  }
  const cleared = await game.state();
  assert.equal(shop(cleared).stations.length, 0);
  assert.equal(shop(cleared).links, 0);
  assert.deepEqual(cleared.field.items, initial.field.items);

  // The same endpoints fail at deck height, span an obstruction when
  // lifted, survive restore and refund both footings exactly once.
  await installMachine(game, 'Hearth', -8, 0);
  await belt();
  await point(-8, 0, -6);
  const start = await press('E');
  const a = shop(start).source;
  assert.equal(stock(start), stock(initial) - 1);
  const low = await point(-8, 0, 6);
  assert.match(shop(low).instructions, /station blocks/);
  await capture();
  const blocked = await press('E');
  assert.equal(stock(blocked), stock(start));
  assert.equal(shop(blocked).stations.length, 2);
  const lifted = await press('PageUp');
  assert.ok(shop(lifted).beltArch);
  assert.match(shop(lifted).instructions, /Continue with post/);
  await capture();
  const built = await press('E');
  const b = shop(built).source;
  assert.deepEqual(shop(built).routes.map(r => [r.from, r.to]), [[a, b]]);
  await press('Escape');
  await checkpoint(game, 'F6');
  const restored = await checkpoint(game, 'F9');
  assert.equal(stock(restored), stock(built));
  await point(-8, 1.46, 0);
  await capture();
  await belt();
  await point(-8, 0.72, -6);
  assert.equal(shop(await press('E')).source, a);
  await point(-8, 0.72, 6);
  assert.equal(shop(await press('Q')).links, 0);
  await press('Escape');
  for (const z of [6, -6, 0]) {
    await point(-8, 0.72, z);
    await press('K');
  }
  const recovered = await game.state();
  assert.equal(shop(recovered).stations.length, 0);
  assert.deepEqual(recovered.field.items, initial.field.items);
  console.log('Conveyor and construction checks passed', game.sha256, game.cwd);
}, { layout: 0 });
