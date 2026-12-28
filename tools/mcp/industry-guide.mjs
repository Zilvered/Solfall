// The plate replay creates electric.sav. See the MCP README for the optional coil-order saves.
// progress/kit copies each one into a separate, fresh hidden valley before F9.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { controls } from './field-kit.mjs';
import { run } from './progress/kit.mjs';

const sources = process.argv.slice(2).filter(arg => arg !== '--small');
if (process.argv.includes('--small')) process.env.SOLFALL_MCP_SMALL = '1';
const stages = [
  ['electric.sav', 5], ['automation.sav', 9], ['five.sav', 10], ['complete.sav', 11],
];
assert.ok(sources.length && sources.length <= stages.length,
  'Use electric.sav [automation.sav [five.sav [complete.sav]]] [--small]');
assert.deepEqual(sources.map(file => basename(file)), stages.slice(0, sources.length).map(([file]) => file));
const titles = [
  'Basic Mechanics', 'Metalworking', 'Primitive Metallurgy', 'Electrical Theory',
  'Electric plate', 'Material Handling', 'Powered Extraction', 'Automated Assembly',
  'Start coil order', 'Factory checks', 'Deliver six coils', 'Take the reading',
];

async function check(game, goal) {
  const { press } = controls(game);
  const start = await game.state();
  const { items, workshop } = start.field;
  const bench = workshop.stations.find(m => m.kind === 'Research bench');
  const benches = ['Workbench', 'Mechanical bench', 'Engineering bench'];
  const workbench = workshop.stations.find(m => benches.includes(m.kind));
  assert.ok(bench && workbench);
  const evidence = { sha256: game.sha256, goal, views: {} };

  async function shot(name, s) {
    const file = await game.capture();
    const png = readFileSync(file);
    const size = [png.readUInt32BE(16), png.readUInt32BE(20)];
    if (process.env.SOLFALL_MCP_SMALL === '1') assert.deepEqual(size, [800, 500]);
    evidence.views[name] = { file: basename(file), size, frame: s.frame, guide: s.guide };
    writeFileSync(join(game.cwd, 'industry-guide.json'), JSON.stringify(evidence, null, 2));
  }

  function screen(s, open) {
    assert.ok(s.hidden && s.low && !s.pack && !s.paused && !s.console.open);
    assert.ok(!s.site.instructions && !s.field.workshop.building);
    assert.equal(s.guide.open, open);
    assert.deepEqual(s.field.items, items);
    assert.deepEqual(s.feet, start.feet);
    assert.equal(s.yaw, start.yaw);
    assert.equal(s.pitch, start.pitch);
    return s.guide;
  }

  function page(s, selected = goal) {
    const g = screen(s, true);
    assert.equal(g.chapter, 'Industry');
    assert.equal(g.goal, goal);
    assert.equal(g.selected, selected);
    assert.equal(g.title, titles[selected]);
    assert.equal(g.done, selected < goal || goal === 11, g.title);
    assert.ok(g.action.trim() && !g.visible);
    return g;
  }

  const opened = await press('J');
  const live = page(opened);
  await shot('next-step', opened);
  if (goal === 5) {
    const samples = ['Mechanical sample', 'Electrical sample'];
    for (const item of samples) {
      const have = (items[item] ?? 0) + (bench.input[item] ?? 0);
      assert.deepEqual(live.costs.find(c => c.item === item), { item, have, need: 4 });
    }
    const electrical = (items['Mechanical sample'] ?? 0) + (bench.input['Mechanical sample'] ?? 0) >= 4;
    assert.match(live.action, electrical ? /engineering bench/i : /workbench/i);
    const candidates = workshop.stations.filter(m => electrical
      ? m.kind === 'Engineering bench' : benches.includes(m.kind));
    assert.ok(candidates.some(m => live.preview.name === m.kind + ' #' + m.id), live.preview.name);
    const other = page(await press('Right'));
    assert.equal(other.focus, 1);
    assert.equal(other.preview.name, 'Research bench #' + bench.id);
    assert.deepEqual(page(await press('Left')).preview, live.preview);
  } else if (goal === 9) {
    assert.equal(live.preview.name, 'Copper ore');
  } else if (goal === 10) {
    const assembler = workshop.stations.find(m => m.kind === 'LV assembler');
    assert.equal(live.preview.name, 'LV assembler #' + assembler.id);
    assert.deepEqual(live.costs, [
      { item: 'Instrument coil', have: 5, need: 6 },
      { item: 'Copper wire', have: assembler.input['Copper wire'] ?? 0, need: 4 },
      { item: 'Steel plate', have: assembler.input['Steel plate'] ?? 0, need: 1 },
    ]);
  } else {
    assert.equal(live.preview.name, 'Research bench #' + bench.id);
    assert.match(live.action, /reading recorded/i);
    assert.match(live.detail, /6\s*\/\s*6 coils/i);
  }
  const held = await game.step(20, ['W', 'R', 'B', 'F', 'E', 'G', 'Tab'], [7, -4]);
  page(held);
  assert.ok(held.field.ticks > opened.field.ticks);
  await game.step(1);

  for (let n = 1; n <= titles.length; n++) {
    const selected = (goal + n) % titles.length;
    const s = await press('Down');
    const entry = page(s, selected);
    if (selected === 4 && goal === 5) {
      assert.match(entry.detail, /LV bender/i);
      const bender = workshop.stations.find(m => m.kind === 'LV bender');
      assert.equal(entry.preview.name, 'LV bender #' + bender.id);
    }
    if (selected === 9 && goal >= 10) assert.match(entry.detail, /4\s*\/\s*4 recorded/i);
    if (selected === 10 && (goal === 9 || goal === 11)) {
      assert.deepEqual(entry.costs, [{ item: 'Instrument coil', have: goal === 9 ? 0 : 6, need: 6 }]);
      await shot('delivery', s);
    }
  }
  page(await press('Up'), goal - 1);
  const first = screen(await press('PageUp'), true);
  assert.equal(first.chapter, 'Workshop');
  assert.equal(first.title, 'Double copper');
  assert.equal(first.selected, 11);
  assert.ok(first.done);
  page(await press('PageDown'));
  assert.equal(screen(await press('PageUp'), true).chapter, 'Workshop');
  const next = page(await press('Home'));
  assert.deepEqual(next.preview, live.preview);

  const tracked = await press('Enter');
  const pin = screen(tracked, false);
  assert.ok(pin.tracked && pin.visible);
  assert.deepEqual(pin.route, live.preview);
  await shot('tracking', tracked);
  page(await press('J'));
  const cleared = page(await press('Backspace'));
  assert.ok(!cleared.tracked && !cleared.route);

  // Let the last belt delivery arrive while the player is reading. Keep the
  // selected page stable until Home, and leave the actual reading to the player.
  if (goal === 10) {
    let s = await game.state();
    for (let i = 0; i < 7 && s.guide.goal === 10; i++) s = await game.step(300);
    const delivered = screen(s, true);
    assert.equal(delivered.goal, 11);
    assert.equal(delivered.selected, 10);
    assert.ok(delivered.done);
    assert.deepEqual(delivered.costs, [{ item: 'Instrument coil', have: 6, need: 6 }]);
    await shot('delivery', s);
    const ready = screen(await press('Home'), true);
    assert.equal(ready.selected, 11);
    assert.equal(ready.done, false);
    assert.match(ready.action, /5 Order.*Read trace.*Enter/);
    await shot('ready', await game.state());
    assert.equal(ready.preview.name, 'Research bench #' + bench.id);
  }
  screen(await press('Escape'), false);
}

for (const [index, source] of sources.entries()) {
  await run(async function industryGuide(game) {
    await check(game, stages[index][1]);
  }, source);
}
