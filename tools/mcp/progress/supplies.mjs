import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, gatherStock } from './kit.mjs';

// Layout 0, after the steam workshop. Walk out along the centre aisle first
// so neither the hearth nor the boiler blocks the route to the deposits.
export async function supplies(game) {
  const { press, aim, take } = controls(game);
  const start = await press('R');
  assert.equal(start.saves.layout, 0);
  assert.equal(start.smooth, false);
  const bench = start.field.workshop.stations.find(m => m.kind === 'Research bench');
  assert.equal(bench?.produced, 4, 'Start after Electrical Theory');
  assert.equal(start.field.items['Stone pick'], 2);

  async function walk(x, z) {
    const { feet: [a, , b] } = await aim(x, 1.65, z);
    await game.step(Math.round(7.5 * Math.hypot(x - a, z - b)), ['Shift', 'W']);
  }

  async function equip(name) {
    const slot = (await game.state()).field.pack.shortcuts.indexOf(name);
    assert.ok(slot >= 0, 'Expected ' + name + ' on the hotbar');
    return press(String((slot + 1) % 10));
  }

  async function gather(item, count, x, y, z, tool) {
    if (tool) await equip(tool);
    const s = await aim(x, y, z);
    await gatherStock(game, s, item, count, tool);
  }

  // The opening's pick lasts through the next copper and coal batches.
  // Only private batch gathering needs the spare for the stone outcrop.
  const oldPick = await equip('Stone pick');
  const quick = oldPick.field.quick_gather;
  assert.equal(oldPick.field.wear, quick ? 256 : 64);
  await press('V');
  await press('W');
  await take('Stone axe', 1, '2');
  await press('Escape');
  await walk(0, -7);
  await gather('Fiber', 16, 3.12, 0.42, -6.9);
  await gather('Resin', 12, -5.68, 1, -6.8, 'Stone axe');
  await walk(-5, -10);
  await gather('Stone', 32, -5.68, 0.18, -10.4);
  await gather('Copper ore', 64, -8, 0.68, -14, 'Stone pick');
  await walk(-12, -10);
  await walk(-13, -18);
  await gather('Coal', 64, -15, 0.68, -22, 'Stone pick');

  // West grove.
  await walk(-20, -15.5);
  await gather('Wood', 24, -17, 1, -14, 'Stone axe');
  await gather('Wood', 24, -20, 1, -19, 'Stone axe');
  await gather('Wood', 24, -24, 1, -14, 'Stone axe');
  await gather('Stone', 64, -23, 0.68, -18, 'Stone pick');
  await walk(-27, -16);
  await gather('Resin', 12, -31, 1, -16, 'Stone axe');

  // The mechanical bench consumed some of the starter wood. Make the
  // shovel from the logs we have actually brought back from the west.
  await press('R');
  await press('V');
  await press('W');
  await take('Stone shovel', 1, '3');
  await press('Escape');

  // East riverbank.
  await walk(0, -5);
  await walk(10, -5);
  await gather('Wood', 24, 8.12, 1, -7.8, 'Stone axe');
  await gather('Clay', 64, 12.72, 0.12, -4.5, 'Stone shovel');
  await gather('Clay', 32, 12.72, 0.12, -4.5, 'Stone shovel');
  await walk(10, -11);
  // Clear the full sand bank for the temporary iron furnace bay.
  await gather('Sand', 64, 10.62, 0, -14.8, 'Stone shovel');
  await gather('Sand', 32, 10.62, 0, -14.8, 'Stone shovel');
  await walk(9, -20);
  await gather('Resin', 12, 8, 1, -24, 'Stone axe');
  await equip('Stone pick');
  const end = await press('R');
  assert.deepEqual(end.feet, [0, 0, 0]);
  assert.equal(end.field.wear, quick ? 64 : 112);
  assert.equal(end.field.items['Stone pick'], quick ? 1 : 2);
  const shovel = end.field.pack.shortcuts.indexOf('Stone shovel');
  assert.equal(end.field.hud.slots[shovel].uses, quick ? 192 : 336);
  assert.ok((await press('Tab')).pack);
  await game.capture();
  assert.ok(!(await press('Escape')).pack);
  return checkpoint(game, 'supplies');
}
