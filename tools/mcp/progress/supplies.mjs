import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint } from './kit.mjs';

// Layout 0, after the steam workshop. Walk out along the centre aisle first
// so neither the hearth nor the boiler blocks the route to the deposits.
export async function supplies(game) {
  const { press, aim, take } = controls(game);
  let start = await press('R');
  assert.equal(start.saves.layout, 0);
  assert.equal(start.smooth, false);
  const bench = start.field.workshop.stations.find(m => m.kind === 'Research bench');
  assert.equal(bench?.produced, 4, 'Start after Electrical Theory');
  assert.equal(start.field.items['Stone pick'], 1);

  // An older electrical checkpoint can predate the physical hotbar.
  if (!start.field.pack.shortcuts.includes('Stone pick')) {
    const p=(await press('E')).field.pack;
    const [slot]=p.slots.find(([,name])=>name==='Stone pick');
    for(let i=0;i<slot;i++) await press('Right');
    await game.step(1,['Shift','1']);
    await game.step(2);
    start=await press('E');
  }

  async function walk(x, z) {
    const { feet: [a, , b] } = await aim(x, 1.65, z);
    await game.step(Math.round(7.5 * Math.hypot(x - a, z - b)), ['Shift', 'W']);
  }

  async function equip(name) {
    let slot=(await game.state()).field.pack.shortcuts.indexOf(name);
    if (slot<0) {
      await press('E');
      await game.step(1,['Ctrl','F']);
      await game.step(2);
      for (const key of name.toUpperCase()) await press(key === ' ' ? 'Space' : key);
      await press('Enter');
      await press('M');
      const made=await press('Enter');
      slot=made.field.pack.shortcuts.indexOf(name);
      assert.ok(slot>=0, made.field.message);
      await press('Tab');
      await press('Backspace');
      await press('E');
    }
    await press(String((slot+1)%10));
  }

  async function gather(item, count, x, y, z) {
    if (item==='Wood' || item==='Resin') await equip('Stone axe');
    else if (item==='Clay' || item==='Sand') await equip('Stone shovel');
    else if (item!=='Fiber') await equip('Stone pick');
    const s = await aim(x, y, z);
    await take(item, (s.field.items[item] ?? 0) + count);
  }

  // Three 64-unit mining batches wear out the first pick.
  await press('V');
  await take('Stone pick', 2, '1');
  await press('Escape');
  await walk(0, -7);
  await gather('Fiber', 16, 3.12, 0.42, -6.9);
  await gather('Resin', 12, -5.68, 1, -6.8);
  await walk(-5, -10);
  await gather('Stone', 32, -5.68, 0.18, -10.4);
  await gather('Copper ore', 64, -8, 0.68, -14);
  await walk(-12, -10);
  await walk(-13, -18);
  await gather('Coal', 64, -15, 0.68, -22);

  // West grove.
  await walk(-20, -15.5);
  await gather('Wood', 24, -17, 1, -14);
  await gather('Wood', 24, -20, 1, -19);
  await gather('Wood', 24, -24, 1, -14);
  await gather('Stone', 64, -23, 0.68, -18);
  await walk(-27, -16);
  await gather('Resin', 12, -31, 1, -16);

  // East riverbank.
  await press('R');
  await walk(0, -5);
  await walk(10, -5);
  await gather('Wood', 24, 8.12, 1, -7.8);
  await gather('Clay', 64, 12.72, 0.12, -4.5);
  await gather('Clay', 32, 12.72, 0.12, -4.5);
  await walk(10, -11);
  await gather('Sand', 64, 10.62, 0, -14.8);
  await walk(9, -20);
  await gather('Resin', 12, 8, 1, -24);
  await equip('Stone pick');
  const end = await press('R');
  assert.deepEqual(end.feet, [0, 0, 0]);
  assert.equal(end.field.wear, start.field.wear);
  assert.equal(end.field.items['Stone pick'], 1);
  assert.ok((await press('Tab')).pack);
  await game.capture();
  assert.ok(!(await press('Escape')).pack);
  return checkpoint(game, 'supplies');
}
