// Use the same tooling at both deposits. Only a belt delivery to a production
// station counts toward the order, even if the pack already contains raw ore.
import assert from 'node:assert/strict';
import { controls } from '../field-kit.mjs';
import { installMachine, selectMachine } from './industrial.mjs';
import { checkpoint, connect, face, machine, place } from './kit.mjs';

export async function extraction(game) {
  const { aim, press } = controls(game);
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
    // Reuse the bender's reclaimed circuits in one machine at a time.
    // End the first conveyor on a post so the mined parcel and its proof
    // stay in the factory while those components are moved between them.
    const step = 2 * Math.sign(x);
    await face(game, drill);
    await selectMachine(game, 'Conveyor');
    assert.equal((await press('E')).field.workshop.source, drill);
    await aim(x + step, 0, -14);
    let s = await press('E');
    const post = s.field.workshop.source;
    assert.equal(machine(s, post).kind, 'Conveyor', s.field.message);
    assert.equal(s.field.workshop.routes.find(r => r.from === drill && r.to === post)?.sections, 1);
    await press('Escape');

    await press('R');
    await game.step(44, ['W']);
    const cable = await connect(game, turbine, drill, 'LV cable', approach);
    assert.equal(cable.sections, sections);

    // Five seconds to mine, up to two for dispatch and half a second in transit.
    // Reclaim the drill before it can complete a second operation.
    await game.step(480);
    s = await face(game, drill);
    assert.equal(machine(s, drill).produced, 1, machine(s, drill).status);
    assert.deepEqual(machine(s, post).output, { [ore]: 1 });
    const recovered = await press('K');
    assert.deepEqual(machine(recovered, post).output, { [ore]: 1 });
    assert.equal(recovered.field.items[ore], before.items[ore]);

    const receiver = await installMachine(game, 'LV electric furnace', x + 2 * step, -14);
    await face(game, receiver);
    if (ore === 'Iron ore') {
      await press('Next');
      await press('Next');
    }
    assert.equal(machine(await game.state(), receiver).job, job);
    assert.equal((await connect(game, post, receiver, 'Belt')).sections, 1);
    s = await game.step(180);
    assert.deepEqual(machine(s, receiver).input, { [ore]: 1 }, machine(s, receiver).status);
    assert.deepEqual(machine(s, post).output, {});
    await game.capture();
    await face(game, receiver);
    await press('K');
    await face(game, post);
    const cleared = await press('K');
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
