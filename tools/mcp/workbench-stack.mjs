// Check the output limit, the smaller remaining batch and non-stackable tools.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { face, place } from './progress/kit.mjs';
import { industrial } from './progress/industrial.mjs';
import { withGame } from './session.mjs';

await withGame(async game => {
  const { press } = controls(game);
  const { perform, step, capture } = game;
  const small = process.env.SOLFALL_MCP_SMALL === '1';
  const [w, h] = small ? [800, 500] : [960, 540];
  const pos = (x, y) => [0.5 + (x - 620) * 0.6 / w, 0.5 + (y - 374) * 0.6 / h];
  async function shiftCraft() {
    await perform({ op: 'step', frames: 2, keys: ['Shift'], pointer: pos(892, 554), left: true });
    return step(3);
  }
  await industrial(game, { Wood: 40, Plank: 0, Fiber: 16 });
  const id = await place(game, 'Workbench', -4, 0, '1');
  const stock = (await face(game, id)).field.items;
  const open = await press('I');
  assert.ok(open.pack && open.field.crafting.bench && !open.console.open);
  assert.equal(open.field.crafting.recipe, 'Stone pick');
  await perform({ op: 'step', frames: 3, pointer: pos(165, 192) });
  await capture();
  const scroll = async x => {
    await perform({ op: 'step', frames: 1, pointer: pos(x, 630), left: true });
    return (await step(2)).field.crafting;
  };
  assert.equal((await scroll(698)).first, 2);
  assert.equal((await scroll(55)).first, 0);
  const tool = await shiftCraft();
  assert.equal(tool.field.items['Stone pick'], 1);
  assert.equal(tool.field.items.Wood, stock.Wood - 2);
  for (let row = 0; row < 3; row++) await press('Down');
  assert.equal((await press('Right')).field.crafting.recipe, 'Saw planks');
  const wood = tool.field.items.Wood;
  assert.ok(wood > 16 && wood % 16 !== 0);
  for (let spent = 0; spent < wood;) {
    const made = await shiftCraft();
    spent = Math.min(spent + 16, wood);
    assert.equal(made.field.items.Plank, spent * 4, made.field.message);
    assert.equal(made.field.items.Wood ?? 0, wood - spent);
  }
  const depleted = await shiftCraft();
  assert.equal(depleted.field.items.Plank, wood * 4);
  await capture();
  await press('Escape');
  console.log('Workbench opened directly. One pick, full plank stacks and remaining wood accounted for.');
}, { layout: 0 });
