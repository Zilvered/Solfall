// Each stage runs in its own hidden valley. Use checkpoints earned on this
// build. The separate industrial-furnace replay starts from synthetic stock.
import assert from 'node:assert/strict';
import { basename, join } from 'node:path';
import { run } from './progress/kit.mjs';
import { opening } from './progress/opening.mjs';
import { lockedOrder } from './progress/order.mjs';
import { plate } from './progress/plate.mjs';
import { steel } from './progress/steel.mjs';
import { studies } from './progress/studies.mjs';
import { supplies } from './progress/supplies.mjs';
import { samples } from './progress/samples.mjs';
import { automation } from './progress/automation.mjs';
import { stock } from './progress/stock.mjs';
import { tooling } from './progress/tooling.mjs';
import { extraction } from './progress/extraction.mjs';
import { coils } from './progress/coils.mjs';
import { trace } from './progress/trace.mjs';
import { water } from './progress/water.mjs';

const stages = new Map([
  ['opening', opening],
  ['locked-order', lockedOrder],
  ['studies', studies],
  ['supplies', supplies],
  ['steel', steel],
  ['plate', plate],
  ['samples', samples],
  ['automation', automation],
  ['stock', stock],
  ['tooling', tooling],
  ['extraction', extraction],
  ['coils', coils],
  ['trace', trace],
  ['water', water],
]);
const [name, source, ...extra] = process.argv.slice(2);
if (name === 'demo') {
  // node tools/mcp/progress.mjs demo [<earned checkpoint.sav>]
  // Each stage exits before the next one restores its predecessor's F6 save.
  const campaign = [
    [opening, 'opening.sav'], [studies, 'electrical.sav'], [supplies, 'supplies.sav'],
    [steel, 'steel.sav'], [plate, 'electric.sav'],
  ];
  const resume = source && campaign.findIndex(([, file]) => file === basename(source));
  assert.ok(!extra.length && (!source || (resume >= 0 && resume < campaign.length - 1)),
    'Use demo alone or resume from opening.sav, electrical.sav, supplies.sav or steel.sav');
  let checkpoint = source;
  let sha256;
  for (const [stage, file] of campaign.slice(source ? resume + 1 : 0)) {
    const result = await run(stage, checkpoint, { demo: true, sha256 });
    checkpoint = join(result.cwd, file);
    sha256 = result.sha256;
  }
  console.log('Demo campaign passed', sha256, checkpoint);
} else {
  assert.ok(stages.has(name), 'Choose a stage: demo, ' + [...stages.keys()].join(', '));
  assert.ok(!extra.length && (name === 'opening' ? !source : source),
    'Use opening alone or provide one .sav checkpoint after the stage name');
  await run(stages.get(name), source);
}
