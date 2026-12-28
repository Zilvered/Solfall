// A small stdio client for the pinned bevy_brp_mcp server. Requires Node 20+.
import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { once } from 'node:events';
import { constants, copyFileSync, createWriteStream, existsSync, mkdirSync, mkdtempSync,
  readFileSync, realpathSync, statSync, unlinkSync, utimesSync } from 'node:fs';
import { createServer } from 'node:net';
import { basename, dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const exe = process.platform === 'win32' ? '.exe' : '';

async function freePort() {
  const socket = createServer();
  socket.listen(0, '127.0.0.1');
  await once(socket, 'listening');
  const port = socket.address().port;
  socket.close();
  await once(socket, 'close');
  return port;
}

function connect(server, cwd) {
  let nextId = 0;
  const pending = new Map();
  function send(fields) {
    server.stdin.write(JSON.stringify({ jsonrpc: '2.0', ...fields }) + '\n');
  }
  function fail(error) {
    for (const cb of pending.values()) cb.reject(error);
    pending.clear();
  }
  server.stdin.on('error', fail);
  server.on('error', fail);
  server.on('exit', code => fail(new Error('Bevy MCP stopped: ' + code)));
  createInterface({ input: server.stdout }).on('line', line => {
    let msg;
    try { msg = JSON.parse(line); } catch { return fail(new Error('Invalid MCP response')); }
    if (msg.method === 'roots/list') return send({ id: msg.id, result: { roots: [] } });
    if (msg.method) return;
    const cb = pending.get(msg.id);
    if (!cb) return;
    pending.delete(msg.id);
    if (msg.error) cb.reject(new Error(msg.error.message));
    else cb.resolve(msg.result);
  });

  async function call(method, params) {
    const id = ++nextId;
    let timer;
    try {
      return await new Promise((resolve, reject) => {
        timer = setTimeout(() => reject(new Error('MCP timeout: ' + method)), 10000);
        pending.set(id, { resolve, reject });
        send({ id, method, params });
      });
    } finally {
      clearTimeout(timer);
      pending.delete(id);
    }
  }

  return async function open(port, token) {
    await call('initialize', { protocolVersion: '2024-11-05', capabilities: { roots: {} },
      clientInfo: { name: 'solfall-gameplay', version: '1.0' } });
    send({ method: 'notifications/initialized' });
    const { tools } = await call('tools/list', {});
    if (!tools.some(t => t.name === 'brp_execute')) throw new Error('Incompatible Bevy MCP version.');
    return async action => {
      const response = await call('tools/call', { name: 'brp_execute',
        arguments: { method: 'solfall/test', port, params: { token, action } } });
      const text = response.content[0].text;
      if (response.isError) throw new Error(text.replaceAll(token, '[redacted]'));
      let result = JSON.parse(text).data?.result;
      // The pinned MCP server spills large worlds to a timestamped file.
      // Keep each child in its own temp directory, even during parallel runs.
      if (result?.status === 'success' && typeof result.filepath === 'string') {
        const name = basename(result.filepath);
        if (!/^brp_response_solfall_test_\d+\.json$/.test(name) || result.filepath !== join(cwd, name)) {
          throw new Error('Unexpected MCP response path');
        }
        const body = readFileSync(result.filepath, 'utf8');
        unlinkSync(result.filepath);
        result = JSON.parse(body);
      }
      if (result?.frame === undefined) throw new Error(text.replaceAll(token, '[redacted]').slice(0, 500));
      return result;
    };
  };
}

export async function withGame(run, {
  layout, settingsFrom, title = false, worldsFrom, lowGraphics = !process.argv.includes('--default-graphics'),
} = {}) {
  if (process.platform !== 'win32') throw new Error('This test launcher targets Windows.');
  const port = await freePort();
  const token = randomBytes(24).toString('hex');
  const local = join(root, 'scratch/ea/mcp/bin/bevy_brp_mcp' + exe);
  const binary = process.env.SOLFALL_BEVY_MCP || (existsSync(local) ? local : 'bevy_brp_mcp' + exe);
  const game = resolve(process.env.SOLFALL_EXE || join(root, 'target/prototype/solfall' + exe));
  const file = readFileSync(game);
  if (!file.includes('SOLFALL_MCP_TOKEN')) throw new Error('Build Solfall with --features dev-mcp before testing.');
  const sha256 = createHash('sha256').update(file).digest('hex');
  console.log('Executable SHA-256', sha256);
  const captures = join(root, 'captures');
  mkdirSync(captures, { recursive: true });
  const cwd = mkdtempSync(join(captures, 'mcp-'));
  console.log('Test directory', cwd);
  if (worldsFrom !== undefined) {
    // A title replay can restart from a previous hidden game. Never read
    // the desktop profile or allow a caller to supply arbitrary file names.
    const previous = realpathSync(worldsFrom);
    if (dirname(previous) !== realpathSync(captures) || !/^mcp-[a-z0-9]+$/i.test(basename(previous))) {
      throw new Error('Pass an isolated MCP game directory');
    }
    for (const profile of ['', 'machine-tour']) {
      const source = join(previous, 'saves', profile);
      if (profile && !existsSync(source)) continue;
      if (realpathSync(source) !== source) throw new Error('Unexpected save directory');
      const saves = join(cwd, 'saves', profile);
      mkdirSync(saves);
      for (const name of ['manual-1', 'manual-2', 'manual-3', 'auto']) {
        for (const ext of ['sav', 'bak1', 'bak2']) {
          const file = join(source, name + '.' + ext);
          if (!existsSync(file)) continue;
          if (realpathSync(file) !== file) throw new Error('Unexpected save path');
          const destination = join(saves, basename(file));
          const { mtime } = statSync(file);
          copyFileSync(file, destination, constants.COPYFILE_EXCL);
          utimesSync(destination, mtime, mtime);
        }
      }
    }
  }
  if (settingsFrom !== undefined) {
    const saves = join(cwd, 'saves');
    mkdirSync(saves, { recursive: true });
    copyFileSync(settingsFrom, join(saves, 'settings.sav'), constants.COPYFILE_EXCL);
  }
  const opts = { windowsHide: true, cwd };
  const server = spawn(binary, [], { ...opts, env: { ...process.env, TMP: cwd, TEMP: cwd, RUST_LOG: 'warn' } });
  const log = createWriteStream(join(cwd, 'test.log'));
  server.stderr.pipe(log, { end: false });
  let child;
  try {
    const command = await connect(server, cwd)(port, token);
    const args = ['--mcp-test=' + port];
    if (layout !== undefined) {
      if (![0, 1, 2].includes(layout)) throw new Error('Unknown valley layout.');
      args.push('--valley=' + layout);
    }
    if (title) {
      if (layout === undefined) throw new Error('The launch screen needs a valley');
      args.push('--mcp-title');
    }
    if (lowGraphics) args.push('--low-graphics');
    child = spawn(game, args, { ...opts, env: { ...process.env, SOLFALL_MCP_TOKEN: token } });
    await once(child, 'spawn');
    child.stderr.pipe(log, { end: false });
    child.stdout.pipe(log, { end: false });
    const stopped = once(child, 'exit');
    const state = () => command({ op: 'state' });
    const deadline = Date.now() + 45000;
    for (;;) {
      try { await state(); break; }
      catch (e) {
        if (child.exitCode !== null || Date.now() >= deadline) throw e;
        await delay(200);
      }
    }
    async function perform(action) {
      const end = Date.now() + 30000;
      let reply = await command(action);
      while (reply.busy) {
        if (Date.now() > end) throw new Error('Timed out: ' + action.op);
        await delay(35);
        reply = await state();
      }
      return reply;
    }
    const step = (frames, keys = [], mouse = [0, 0]) => perform({ op: 'step', frames, keys, mouse });
    const capture = async () => join(cwd, 'frame-' + (await perform({ op: 'capture' })).shots + '.png');
    await run({ cwd, state, step, capture, perform, sha256 });
    await command({ op: 'exit' });
    const [code] = await Promise.race([stopped, delay(5000, [-1], { ref: false })]);
    if (code !== 0) throw new Error('Game did not exit cleanly: ' + code);
  } finally {
    if (child && child.exitCode === null) child.kill();
    server.kill();
    log.end();
  }
}
