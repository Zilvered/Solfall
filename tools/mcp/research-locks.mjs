// Replay the first earned study with locked supplies and then unlock them.
import assert from 'node:assert/strict';
import { controls, packSlot } from './field-kit.mjs';
import { face, machine, run } from './progress/kit.mjs';

async function researchLocks(game) {
  const { press } = controls(game);
  const sample = 'Mechanical sample';
  const initial = await game.state();
  const lab = initial.field.workshop.stations.find(m => m.kind === 'Research bench').id;
  const research = async () => {
    await face(game, lab);
    await press('I');
    assert.equal((await press('4')).console.tab, 'Research');
  };
  const toggle = async expected => {
    const s = await press('Tab');
    const [slot] = s.field.pack.slots.find(([, name]) => name === sample);
    await game.perform({ op: 'step', frames: 3, pointer: packSlot(slot) });
    const locked = (await press('L')).field.pack.slots.find(([i]) => i === slot);
    assert.equal(locked[2], expected);
    await press('Escape');
  };
  await research();
  await press('Down'); // Explicitly select Cancel on the active first study.
  const cancelled = await press('Enter');
  assert.equal(cancelled.field.items[sample], 4);
  assert.equal(machine(cancelled, lab).progress, 0);
  await press('Escape');
  await toggle(true);
  await research();
  const refused = await press('Enter');
  assert.equal(refused.field.items[sample], 4);
  assert.equal(machine(refused, lab).input[sample] ?? 0, 0);
  assert.match(refused.console.notice, /unlock|locked/i);
  await game.capture();
  await press('Escape');
  await toggle(false);
  await research();
  const loaded = await press('Enter');
  assert.equal(loaded.field.items[sample] ?? 0, 0);
  assert.equal(machine(loaded, lab).input[sample], 4);
  await game.capture();
}

assert.ok(process.argv[2], 'Pass opening.sav from progress.mjs opening');
await run(researchLocks, process.argv[2]);
