// Run with a dev-mcp + first-plate-demo executable. No stock, unlocks or save imports.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { withGame } from './session.mjs';

if (process.argv.includes('--small')) {
  process.env.SOLFALL_MCP_SMALL = '1';
  delete process.env.SOLFALL_MCP_720;
}

await withGame(async game => {
  const { press } = controls(game);
  const { perform, step } = game;
  const small = process.env.SOLFALL_MCP_SMALL === '1' && process.env.SOLFALL_MCP_720 !== '1';
  const [w, h] = small ? [800, 500] : [960, 540];
  const at = (x, y) => [0.5 + (x - 620) * 0.6 / w, 0.5 + (y - 374) * 0.6 / h];
  const card = i => at(146 + 264 * (i % 3), 116 + 60.5 * Math.floor(i / 3));
  const slot = at(80, 616);
  const point = (pointer, input = {}) => perform({ op: 'step', frames: 2, pointer, ...input });
  const shop = s => s.field.workshop;
  const first = s => s.field.hud.slots[0]?.build;

  async function drag(from) {
    await point(from);
    for (const pointer of [from, at(381, 310), slot]) await point(pointer, { left: true });
    return point(slot);
  }
  function locked(s) {
    assert.ok(shop(s).buildMenu && !s.pack && !s.paused, 'Locked card must keep Build open');
    assert.equal(shop(s).building, null);
    assert.equal(first(s), 'Workbench', 'Locked card replaced the existing shortcut');
    assert.equal(shop(s).stations.length, 0);
  }

  const start = await step(30);
  assert.ok(start.hidden && start.low && !start.paused);
  assert.deepEqual(start.field.items, {});
  assert.ok(shop(await press('B')).buildMenu);
  await point(card(1));
  await step(1, ['Shift', '1']);
  assert.equal(first(await step(3)), 'Hearth');
  assert.equal(first(await drag(card(0))), 'Workbench');

  // The original grid indices remain stable, including gaps between locked cards.
  for (const i of [10, 11, 14, 15, 16, 19]) {
    await point(card(i));
    await point(card(i), { left: true });
    locked(await point(card(i)));
    locked(await press('Enter'));
    await step(1, ['Shift', '1']);
    locked(await step(3));
    if ([10, 15, 19].includes(i)) console.log('Full-game card', i, await game.capture());
    locked(await drag(card(i)));
  }
  await point(card(0));
  await point(card(0), { right: true });
  await point([0.98, 0.98]);
  await step(3);
  console.log('Material rows restored', await game.capture());
  await press('Escape');
  assert.equal(shop(await press('1')).building, 'Workbench');
  await press('Escape');
  await press('B');
  assert.equal(shop(await press('0')).building, 'LV bender');
  assert.equal(shop(await press('Next')).building, 'Shore intake');
  assert.equal(shop(await press('Prev')).building, 'LV bender');
  await press('Escape');
  await point([0.98, 0.98]);

  async function search(text) {
    await step(1, ['Ctrl', 'F']);
    await step(2);
    await perform({ op: 'step', frames: 2, text });
    return (await press('Enter')).field;
  }

  await press('V');
  for (const query of ['electrical sample', 'belt', 'drill head', 'rotor']) {
    assert.equal((await press('G')).field.crafting.recipe, 'Press graphite');
    const { crafting } = await search(query);
    assert.equal(crafting.search, query);
    assert.deepEqual(crafting.visible, query === 'rotor' ? ['Turbine rotor'] : []);
    assert.equal(crafting.recipe, query === 'rotor' ? 'Turbine rotor' : null);
  }

  const pack = await press('Tab');
  assert.ok(pack.pack && !pack.field.crafting);
  for (const query of ['electrical sample', 'belt section', 'drill head', 'instrument coil']) {
    const { pack } = await search(query);
    assert.ok(pack.book && !pack.typing);
    assert.equal(pack.search, query);
    assert.equal(pack.selected, null, query);
    assert.equal(pack.recipe, null);
    assert.equal((await press('P')).field.pack.pinned, null);
    await press('Backspace');
  }
  // Steam valve follows the excluded items in the unfiltered catalog. U opens
  // the full list from search, so a raw enum index would land on the wrong item.
  assert.equal((await search('steam valve')).pack.selected, 'Steam valve');
  const valve = (await press('U')).field.pack;
  assert.ok(valve.uses && valve.selected === 'Steam valve');
  const recipe = (await press('R')).field.pack;
  assert.equal(recipe.recipe, 'Fit steam valve');
  assert.equal((await press('M')).field.crafting.recipe, 'Fit steam valve');
  console.log('Allowed bench recipe', await game.capture());
  const done = await press('Escape');
  assert.ok(!done.pack && !done.paused);
  assert.deepEqual(done.field.items, {});
  assert.equal(shop(done).stations.length, 0);
  console.log('Demo build, shortcuts, crafting and catalog passed', game.sha256, game.cwd);
}, { layout: 0, lowGraphics: true });
