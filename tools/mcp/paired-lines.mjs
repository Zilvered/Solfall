// The private fixture funds research and materials only. Follow the two
// real seam sites in src/install/tests/dual_line.rs with player controls.
import assert from 'node:assert/strict';
import { controls } from './field-kit.mjs';
import { checkpoint as restore, industrial } from './progress/industrial.mjs';
import { checkpoint, connect, face, machine, place, run } from './progress/kit.mjs';

async function steam(game) {
  const { press, aim, take } = controls(game);
  await industrial(game, { Coal: 12, Charcoal: 7, Iron: 0, RawIron: 0, RawCopper: 0 });

  // Clear the patch before the pipe occupies it. No quick-gather action.
  await press('R');
  await game.step(35, ['W']);
  await aim(3.12, 0.42, -6.9);
  for (let n = 4; n <= 16; n += 4) await take('Fiber', n, 'C');
  await press('R');
  await place(game, 'Workbench', -4, 0, '1');
  const boiler = await place(game, 'Boiler', 0, -8, '3');

  // Aim down to the riverbed and return inland with X still selected.
  await press('R');
  await game.step(90, ['Shift', 'D']);
  await aim(16, -0.47, 0);
  await press('B');
  await press('9');
  for (let i = 0; i < 4; i++) await press('Next');
  const wet = await press('E');
  const intake = wet.field.workshop.stations.at(-1);
  assert.equal(intake.kind, 'Shore intake', wet.field.message);
  assert.deepEqual([intake.pose[0][0], intake.pose[0][2]], [16, 0]);
  const pipe = await connect(game, intake.id, boiler, 'Water pipe', () => press('R'));
  assert.equal(pipe.ports.length, 2);
  assert.match(machine(await game.state(), intake.id).status, /Supplying 1 L/);
  console.log('Water online', pipe.faces, pipe.sections);

  await press('R');
  await game.step(30, ['Shift', 'W']);
  const west = await place(game, 'LV turbine', -8, -10, '9');
  const east = await place(game, 'LV turbine', 6, -10, '9');
  for (const turbine of [west, east]) {
    const steam = await connect(game, boiler, turbine, 'Steam pipe');
    console.log('Steam to turbine', turbine, steam.faces, steam.sections);
  }
  const s = await face(game, boiler);
  assert.equal(s.field.workshop.links, 3);
  await game.capture();
  await checkpoint(game, 'steam-pair');
}

// The empty aisle at Z = -4 gives both sides a repeatable approach.
// Walk around the bench, boiler and the tree west of the stone pile.
async function aisle(game, x, z) {
  await controls(game).press('R');
  await game.step(30, ['Shift', 'W']);
  await game.step(Math.round(Math.abs(x) * 7.5), ['Shift', x < 0 ? 'A' : 'D']);
  const s = await game.step(Math.round((-z - 4) * 7.5), ['Shift', 'W']);
  assert.ok(Math.hypot(s.feet[0] - x, s.feet[2] - z) < 0.12, 'Blocked aisle at ' + s.feet);
}

async function feedBank(game, turbine, loads) {
  const outlets = new Set();
  for (const id of loads) {
    const line = await connect(game, turbine, id, 'LV cable');
    outlets.add(line.faces[0]);
    console.log('LV cable', turbine, id, line.faces, line.sections);
  }
  assert.equal(outlets.size, 4, 'Each load needs its own turbine outlet');
}

async function electrify(game) {
  const { aim, press } = controls(game);
  const { stations, links } = (await game.state()).field.workshop;
  assert.equal(links, 3);
  const [, boiler, intake, west, east] = stations;
  assert.equal(boiler.kind, 'Boiler');
  assert.equal(intake.kind, 'Shore intake');
  assert.deepEqual([west.pose[0][0], east.pose[0][0]], [-8, 6]);
  await aisle(game, -10, -10.67);
  const cu = await place(game, 'LV drill', -8, -14, '9', 'Next', 'Next');
  const copper = await place(game, 'LV electric furnace', -12, -12, '1', 'Prev');
  const wire = await place(game, 'LV assembler', -12, -6, '0', 'Next', 'Next');
  const coils = await place(game, 'LV assembler', -4, -14, '0', 'Next', 'Next');
  await place(game, 'Research bench', -4, -18, '5');
  await face(game, wire);
  await press('Prev');
  assert.equal(machine(await press('Prev'), wire).job, 'Draw copper');
  await feedBank(game, west.id, [cu, copper, wire, coils]);
  await game.capture();

  await aisle(game, 4, -12);
  const fe = await place(game, 'LV drill', 6, -14, '9', 'Next', 'Next');
  const iron = await place(game, 'LV electric furnace', 10, -10, '1', 'Prev');
  const steel = await place(game, 'LV electric furnace', 4, -2, '1', 'Prev');
  const bender = await place(game, 'LV bender', 2, -12, '9', 'Next');
  await face(game, iron);
  await press('Next');
  assert.equal(machine(await press('Next'), iron).job, 'Smelt iron');
  await feedBank(game, east.id, [fe, iron, steel, bender]);
  await game.capture();

  // E on a clear bay places and pays for a free-standing turning post.
  await aim(2, 0, -6);
  await press('B');
  await press('1');
  for (let n = 0; n < 5; n++) await press('Prev');
  const post = await press('E');
  const corner = machine(post, post.field.workshop.source);
  assert.equal(corner.kind, 'Conveyor');
  assert.deepEqual(corner.pose[0], [2, 0, -6]);
  await press('Escape');
  await press('R');
  await face(game, steel);
  const selected = await press('Prev');
  assert.equal(machine(selected, steel).job, 'Forge steel');
  assert.equal(selected.field.workshop.links, 11);
  await checkpoint(game, 'lv-pair');
}

async function conveyors(game, ids) {
  const { press } = controls(game);
  const { cu, copper, wire, coils, fe, iron, steel, bender, corner, lab } = ids;
  // Pin Conveyor once and use the same shortcut for every span. Selecting
  // the tool before aiming puts both ports in construction range.
  await press('B');
  for (const key of ['Up', 'Prev', 'Prev']) await press(key);
  await game.step(1, ['Shift', '0']);
  assert.equal((await game.step(3)).field.hud.slots[9].build, 'Conveyor');
  await press('Escape');

  async function span(from, to, sections, preview = false) {
    const before = await press('0');
    assert.equal(before.field.workshop.building, 'Conveyor');
    await face(game, from);
    assert.equal((await press('E')).field.workshop.source, from);
    const ghost = await face(game, to);
    assert.match(ghost.field.workshop.instructions, /Join port/);
    if (preview) await game.capture();
    const result = await press('E');
    const shop = result.field.workshop;
    assert.equal(shop.links, before.field.workshop.links + 1, result.field.message);
    const link = shop.routes.find(r => r.kind === 'Belt' && r.from === from && r.to === to);
    assert.equal(link?.sections, sections, result.field.message);
    console.log('Belt', from, to, sections);
    if (shop.building) await press('Escape');
  }

  await aisle(game, -10, -10.67);
  await span(cu, copper, 3);
  await span(copper, wire, 3);
  await span(wire, coils, 8, true);
  await aisle(game, 4, -12);
  await span(fe, iron, 4);
  await span(iron, steel, 7);
  await span(steel, corner, 3);
  await span(corner, bender, 3, true);
  await aisle(game, -1.73, -12.4);
  await span(bender, coils, 4);
  await span(coils, lab, 2);
  await game.capture();
  await checkpoint(game, 'belt-pair');
}

async function lightBoiler(game, { boiler, steel, lab, coils }) {
  const { press } = controls(game);
  await press('R');
  await face(game, steel);
  const primed = await press('C');
  assert.deepEqual(machine(primed, steel).input, { Charcoal: 6 });
  await press('R');
  await game.step(30, ['Shift', 'W']);
  await face(game, boiler);
  assert.equal((await press('I')).console.id, boiler);
  // Shift-click the coal input for the whole stack. The boiler can burn
  // the first coal immediately, so measure what left the pack.
  await game.perform({ op: 'step', frames: 2, keys: ['Shift'], left: true, pointer: [0.75, 0.13] });
  const lit = await game.step(3);
  assert.equal(primed.field.items.Coal, 12);
  assert.equal(lit.field.items.Coal ?? 0, 0, lit.console.notice);
  assert.match(machine(lit, boiler).status, /warming/);
  await press('Escape');
  await aisle(game, -1.73, -12.4);
  await face(game, lab);
  assert.equal((await press('I')).console.id, lab);
  assert.equal((await press('5')).console.tab, 'Order');
  const opened = await press('Enter');
  assert.equal(opened.console.notice, 'Start order applied');
  assert.match(machine(opened, lab).status, /^Coils 0\/6/);
  assert.equal(machine(opened, coils).status, 'Needs 4 Copper wire');
  await press('Escape');
  await checkpoint(game, 'running-pair');
}

async function runOrder(game, ids) {
  const { press } = controls(game);
  const { lab, coils, bender, wire, cu, fe, west, east } = ids;
  const status = s => machine(s, lab).status;
  let s = await game.state();
  if (!status(s).startsWith('Coils ')) {
    await lightBoiler(game, ids);
    s = await game.state();
  }
  const stock = s.field.items;
  await face(game, coils);
  const five = state => status(state).startsWith('Coils 5/6');
  const expectPartial = machine(s, wire).produced === 0;
  // Capture one partial delivery. A five-second sample is shorter than the
  // assembler cycle, so coil five cannot be skipped on the way to six.
  let partial = false;
  let previous;
  for (let i = 0; !five(s) && i < 240; ++i) {
    s = await game.step(300);
    const assembler = machine(s, coils);
    if (!partial && assembler.input['Copper wire'] === 2) {
      assert.equal(assembler.status, 'Needs 2 more Copper wire');
      await game.capture();
      partial = true;
    }
    if (previous !== status(s) || i % 12 === 0) {
      console.log('Order', s.frame, status(s), 'drills', machine(s, cu).produced, machine(s, fe).produced,
        'turbines', machine(s, west).status, machine(s, east).status);
      previous = status(s);
    }
  }
  assert.ok(five(s), JSON.stringify(s.field.workshop.stations));
  if (expectPartial) assert.ok(partial, 'Expected a two-wire delivery at the coil assembler');
  await face(game, lab);
  await press('I');
  await press('5');
  assert.equal((await press('Enter')).console.notice, 'Waiting for coil 6 of 6 by belt');
  await game.capture();
  await press('Escape');
  assert.deepEqual((await game.state()).field.items, stock);
  await checkpoint(game, 'five-pair');
  s = await restore(game, 'F9');
  assert.ok(five(s), status(s));
  assert.equal(s.field.workshop.links, 20);
  assert.deepEqual(s.field.items, stock);
  for (let i = 0; i < 36 && five(s); ++i) s = await game.step(300);
  assert.match(status(s), /^Coils 6\/6/);
  assert.equal(s.field.objective, 'Read the trace at the research bench');
  assert.equal(machine(s, coils).produced, 6);
  assert.equal(machine(s, bender).produced, 6);
  assert.ok(machine(s, wire).produced >= 24);
  const belts = s.field.workshop.routes.filter(r => r.kind === 'Belt');
  assert.equal(belts.length, 9);
  assert.ok(belts.every(r => r.transfers > 0), JSON.stringify(belts));
  assert.equal(belts.find(r => r.to === lab).transfers, 6);
  assert.deepEqual(s.field.items, stock);
  await face(game, lab);
  await press('I');
  assert.equal((await press('5')).console.tab, 'Order');
  const read = await press('Enter');
  assert.equal(read.console.notice, 'Read trace applied');
  assert.equal(read.field.objective, 'First Shift complete');
  await game.step(80);
  await game.capture();
  await press('Escape');
  console.log('Five coils delivered before reload, sixth after. Belt transfers', belts.map(r => r.transfers));
}

async function pairedLines(game) {
  if (!(await game.state()).field.workshop.links) await steam(game);
  if ((await game.state()).field.workshop.links === 3) await electrify(game);
  const s = await game.state();
  assert.equal(s.field.workshop.stations.length, 15);
  // Identify stations by their actual bays, including the two independent
  // drills and three furnaces. Placement and reload must agree on the map.
  const id = (x, z) => {
    const m = s.field.workshop.stations.find(m => m.pose[0][0] === x && m.pose[0][2] === z);
    assert.ok(m, 'Missing station at ' + [x, z]);
    return m.id;
  };
  const ids = {
    boiler: id(0, -8), west: id(-8, -10), east: id(6, -10),
    cu: id(-8, -14), copper: id(-12, -12), wire: id(-12, -6),
    fe: id(6, -14), iron: id(10, -10), steel: id(4, -2),
    corner: id(2, -6), bender: id(2, -12), coils: id(-4, -14), lab: id(-4, -18),
  };
  if (s.field.workshop.links === 11) await conveyors(game, ids);
  assert.equal((await game.state()).field.workshop.links, 20);
  await runOrder(game, ids);
}

await run(pairedLines, process.argv[2]);
