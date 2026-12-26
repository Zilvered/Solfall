// Each stage runs in its own hidden valley. Pass a checkpoint from a completed run.
import assert from 'node:assert/strict';
import { run } from './progress/kit.mjs';
import { opening } from './progress/opening.mjs';
import { lockedOrder } from './progress/order.mjs';
import { plate } from './progress/plate.mjs';
import { steel } from './progress/steel.mjs';
import { studies } from './progress/studies.mjs';
import { supplies } from './progress/supplies.mjs';
import { water } from './progress/water.mjs';

const stages = new Map([
  ['opening', opening],
  ['locked-order', lockedOrder],
  ['studies', studies],
  ['supplies', supplies],
  ['steel', steel],
  ['plate', plate],
  ['water', water],
]);
const [name, source, ...extra] = process.argv.slice(2);
assert.ok(stages.has(name), 'Choose a stage: ' + [...stages.keys()].join(', '));
assert.ok(!extra.length && (name === 'opening' ? !source : source),
  'Use opening alone or provide one .sav checkpoint after the stage name');
await run(stages.get(name), source);
