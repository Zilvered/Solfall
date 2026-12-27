// Use the same tooling at both deposits. Only a belt delivery to a production
// station counts toward the order, even if the pack already contains raw ore.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { checkpoint, connect, face, machine, place } from './kit.mjs';

export async function extraction(game) {
  const { press } = controls(game);
  const start = await game.state();
  assert.match(start.field.objective, /Deliver six automated coils/);
  const turbine = start.field.workshop.stations.find(m => m.kind === 'LV turbine').id;

  async function prove(x, ore, job, sections) {
    // Clear the whole workshop along the centre aisle before turning.
    async function approach() {
      await press('R');
      await game.step(75, ['Shift', 'W']);
      await game.step(Math.abs(x) * 7.5, ['Shift', x < 0 ? 'A' : 'D']);
    }

    await approach();
    const before = (await game.state()).field;
    const drill = await place(game, 'LV drill', x, -14, '9', 'Next', 'Next');
    const hearth = await place(game, 'Hearth', x + 2 * Math.sign(x), -14, '2');
    let s = await face(game, hearth);
    if (ore === 'Iron ore') {
      await press('Next');
      s = await press('Next');
    }
    assert.equal(machine(s, hearth).job, job);
    assert.equal((await connect(game, drill, hearth, 'Belt')).sections, 1);

    await press('R');
    await game.step(44, ['W']);
    const cable = await connect(game, turbine, drill, 'LV cable', approach);
    assert.equal(cable.sections, sections);

    // Five seconds to mine, up to two for dispatch and half a second in transit.
    // Inspect the receiver before a second extraction can complete.
    await game.step(480);
    s = await face(game, hearth);
    assert.equal(machine(s, drill).produced, 1, machine(s, drill).status);
    assert.deepEqual(machine(s, hearth).input, { [ore]: 1 }, machine(s, hearth).status);
    await game.capture();

    await face(game, drill);
    await press('Q');
    await face(game, hearth);
    const cleared = await press('Q');
    assert.equal(cleared.field.workshop.stations.length, before.workshop.stations.length);
    assert.equal(cleared.field.workshop.links, before.workshop.links);
    assert.deepEqual(cleared.field.items, { ...before.items, [ore]: (before.items[ore] ?? 0) + 1 });
    console.log('Delivered', ore, 'and recovered the line at frame', cleared.frame);
  }

  await prove(-8, 'Copper ore', 'Smelt copper ore', 6);
  await prove(6, 'Iron ore', 'Smelt iron', 5);
  await press('R');
  await checkpoint(game, 'extraction');
}
