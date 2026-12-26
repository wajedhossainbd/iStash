#!/usr/bin/env node
// End-to-end check of two Switch engines: link, copy and paste, files, a killed engine. See README.md.
// `e2e.mjs --engine <path>` runs both here; `e2e.mjs side <engine> <port>` runs one engine for a kit elsewhere.
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readSync, rmSync, statSync, writeFileSync, writeSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { crc32, deflateSync } from 'node:zlib';

const MB = 1024 * 1024;
const TAKEN = [47800, 47900, 47901]; // the installed Switch and View
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (v) => process.stdout.write(`${JSON.stringify(v)}\n`);

// ---------- One side: an engine in its own temp folder, and the files it sends and gets ----------

function hashFile(path) {
  const h = createHash('sha256'), fd = openSync(path, 'r'), buf = Buffer.alloc(MB);
  try { for (let n; (n = readSync(fd, buf)) > 0;) h.update(buf.subarray(0, n)); } finally { closeSync(fd); }
  return h.digest('hex');
}

/** { 'folder/a b.txt': sha256 } for files and folders, named from `base`. */
function hashTree(paths, base, out = {}) {
  for (const p of paths) {
    if (statSync(p).isDirectory()) hashTree(readdirSync(p).map((n) => join(p, n)), base, out);
    else out[relative(base, p).replaceAll('\\', '/')] = hashFile(p);
  }
  return out;
}

function randomFile(path, size) {
  const fd = openSync(path, 'w');
  try { for (let left = size; left > 0; left -= MB) writeSync(fd, randomBytes(Math.min(left, MB))); } finally { closeSync(fd); }
}

/** A real 256x256 picture of noise, about 190 KB. */
function png() {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]), len = Buffer.alloc(4), crc = Buffer.alloc(4);
    len.writeUInt32BE(data.length); crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13); head.writeUInt32BE(256, 0); head.writeUInt32BE(256, 4); head[8] = 8; head[9] = 2;
  const rows = Buffer.concat(Array.from({ length: 256 }, () => Buffer.concat([Buffer.alloc(1), randomBytes(256 * 3)])));
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', head), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}

function side(engine, port) {
  if (!engine || !(port > 1023) || TAKEN.includes(port)) throw new Error(`side <engine> <port>: a free port, not ${TAKEN.join(', ')}`);
  const dir = mkdtempSync(join(tmpdir(), 'istash-e2e-')), src = join(dir, 'out');
  mkdirSync(src);
  let child = null, made = 0;
  const does = {
    start() {
      // Without --test the engine would use the real clipboard, mouse, port and settings. An engine that knows it
      // names it in its usage line, which is all it prints when started without --json.
      const usage = spawnSync(engine, [], { encoding: 'utf8', timeout: 5000 });
      if (usage.error) throw new Error(`${engine}: ${usage.error.message}`);
      if (!`${usage.stdout}${usage.stderr}`.includes('--test')) throw new Error('this engine has no --test mode, so it was not started: it would use the real clipboard, mouse and settings');
      const c = child = spawn(engine, ['--json', '--test', dir, '--port', String(port)], { stdio: ['pipe', 'pipe', 'ignore'] });
      c.stdin.on('error', () => {}); // it was killed
      createInterface({ input: c.stdout }).on('line', (line) => { try { say({ event: JSON.parse(line) }); } catch { /* not an event */ } });
      c.on('exit', (code) => say({ event: { type: 'exit', code } }));
    },
    /** Answers once it is gone, so its exit isn't taken for the next engine's. */
    kill() { return new Promise((r) => { child.once('exit', () => r()); child.kill('SIGKILL'); }); },
    send({ command }) { child.stdin.write(`${JSON.stringify(command)}\n`); },
    /** Test files: `kind` is a size in bytes, "folder" or "picture". */
    make({ kind }) {
      const base = join(src, String(++made));
      mkdirSync(base);
      const path = join(base, kind === 'folder' ? `Folder ${port}-${made}` : `file ${port}-${made}${kind === 'picture' ? '.png' : '.bin'}`);
      if (kind === 'picture') writeFileSync(path, png());
      else if (kind !== 'folder') randomFile(path, kind);
      else {
        mkdirSync(join(path, 'inner', 'deep'), { recursive: true });
        randomFile(join(path, 'empty.txt'), 0);
        randomFile(join(path, 'ছবি é.dat'), 3000);
        randomFile(join(path, 'inner', 'deep', 'b.bin'), 2 * MB + 17);
      }
      return { path, hashes: hashTree([path], base) };
    },
    /** Hashes of what arrived, named from the folder the files were put in. */
    hash({ paths, drop }) {
      const base = drop ? join(dir, 'drop') : join(paths[0], '..');
      return hashTree(paths, base);
    },
  };
  const end = () => { child?.kill('SIGKILL'); setTimeout(() => { rmSync(dir, { recursive: true, force: true, maxRetries: 5 }); process.exit(0); }, 300); };
  createInterface({ input: process.stdin }).on('line', async (line) => {
    const { id, do: what, ...args } = JSON.parse(line);
    try { say({ id, result: (await does[what](args)) ?? null }); } catch (e) { say({ id, error: e.message }); }
  }).on('close', end);
  process.stdout.on('error', () => {}); // the kit was stopped: still clean up
  process.on('SIGINT', end).on('SIGTERM', end);
}

// ---------- The kit ----------

class Side {
  events = []; #waiting = new Map(); #next = 0; #gone = '';
  constructor(name, child) {
    this.name = name; this.child = child;
    createInterface({ input: child.stdout }).on('line', (line) => {
      let m; try { m = JSON.parse(line); } catch { return; }
      if (m.event) this.events.push(m.event);
      else { const w = this.#waiting.get(m.id); this.#waiting.delete(m.id); m.error ? w?.rej(new Error(`${name}: ${m.error}`)) : w?.res(m.result); }
    });
    child.stdin.on('error', () => {});
    child.on('exit', () => { this.#gone = `${name}: its program ended`; for (const w of this.#waiting.values()) w.rej(new Error(this.#gone)); });
  }
  do(what, args = {}) {
    if (this.#gone) return Promise.reject(new Error(this.#gone));
    return new Promise((res, rej) => { this.#waiting.set(++this.#next, { res, rej }); this.child.stdin.write(`${JSON.stringify({ id: this.#next, do: what, ...args })}\n`); });
  }
  send(command) { return this.do('send', { command }); }
  /** The first event after `from` that `want` accepts. */
  async wait(want, what, secs = 15, from = 0) {
    for (const end = Date.now() + secs * 1000; Date.now() < end; await sleep(20)) {
      const e = this.events.slice(from).find(want);
      if (e) return e;
    }
    const last = this.events.filter((e) => e.type === 'notice').at(-1)?.text;
    throw new Error(`${this.name}: no ${what} within ${secs} s${last ? ` (it last said: ${last})` : ''}`);
  }
}

const same = (got, want) => {
  const off = [...new Set([...Object.keys(want), ...Object.keys(got)])].filter((k) => got[k] !== want[k]);
  if (off.length) throw new Error(`not equal: ${off.map((k) => `${k} (${got[k] ? want[k] ? 'other content' : 'not sent' : 'missing'})`).join(', ')}`);
};
const linked = (key) => (e) => e.type === 'devices' && e.devices.some((d) => d[key]);
class Skip extends Error {}

async function run({ a, b, addr }) {
  const results = [];
  let broken = '';
  const check = async (name, fn) => {
    const t = Date.now();
    let r = 'PASS', note = '';
    try { if (broken) throw new Skip(broken); note = (await fn()) ?? ''; } catch (e) { r = e instanceof Skip ? 'SKIP' : 'FAIL'; note = e.message; }
    results.push([name, r, `${((Date.now() - t) / 1000).toFixed(1)} s`, note]);
    process.stderr.write(`${r}  ${name}\n`);
    return r === 'PASS';
  };

  const link = async (pairing) => {
    const from = [a.events.length, b.events.length];
    await a.send({ connect_addr: addr });
    if (pairing) {
      const [x, y] = await Promise.all([a, b].map((s, i) => s.wait((e) => e.type === 'pair', 'pairing code', 20, from[i])));
      if (x.code !== y.code) throw new Error(`different pairing codes: ${x.code} and ${y.code}`);
      await Promise.all([a.send({ pair: true }), b.send({ pair: true })]);
    }
    await a.wait(linked('controlling'), 'link', 20, from[0]);
    await b.wait(linked('controlledBy'), 'link', 20, from[1]);
    if (!pairing && [a, b].some((s, i) => s.events.slice(from[i]).some((e) => e.type === 'pair'))) throw new Error('asked to pair again');
  };
  let board = false;
  const ready = async (s) => { const from = s.events.length; await s.do('start'); return s.wait((e) => e.type === 'ready' || e.type === 'exit', 'start', 15, from).then((e) => { if (e.type === 'exit') throw new Error(`${s.name}: the engine stopped at start`); return e; }); };
  if (!await check('Both engines start in test mode', async () => { const r = await Promise.all([ready(a), ready(b)]); board = r.every((e) => e.board); })) broken = 'the engines did not start';
  if (!await check('Link up, same pairing code on both', () => link(true))) broken ||= 'no link';

  const ways = [[a, b], [b, a]];
  const needsBoard = () => { if (!board) throw new Skip('this engine has no shared clipboard yet'); };
  /** Copies on one side and waits for it on the other's clipboard. */
  const copy = async (from, to, content, what, secs) => {
    const n = to.events.length;
    await from.send({ test_copy: content });
    const got = await to.wait((e) => e.type === 'test_board', 'copy on its clipboard', secs, n);
    const told = await to.wait((e) => e.type === 'clipboard', 'clipboard event', 5, n);
    if (told.what !== what) throw new Error(`the clipboard event says ${told.what}, not ${what}`);
    return got;
  };
  const text = async (from, to) => {
    const t = `Text ${randomBytes(6).toString('hex')} é বাংলা\nline 2`;
    const got = (await copy(from, to, { text: t }, 'text', 10)).text;
    if (got?.replaceAll('\r\n', '\n') !== t) throw new Error('another text arrived');
  };
  for (const [from, to] of ways) {
    const way = `${from.name} to ${to.name}`;
    await check(`Copy text, ${way}`, () => { needsBoard(); return text(from, to); });
    await check(`Copy a picture, ${way}`, async () => {
      needsBoard();
      const made = await from.do('make', { kind: 'picture' });
      const got = await copy(from, to, { png: made.path }, 'picture', 15);
      same(Object.values(await to.do('hash', { paths: [got.png] })), Object.values(made.hashes));
    });
    for (const [label, kind] of [['a 1 KB file', 1024], ['a 50 MB file', 50 * MB], ['a folder', 'folder']]) {
      await check(`Copy ${label}, ${way}`, async () => {
        needsBoard();
        const made = await from.do('make', { kind });
        const got = await copy(from, to, { files: [made.path] }, 'files', 120);
        same(await to.do('hash', { paths: got.files }), made.hashes);
      });
      await check(`Send ${label}, ${way}`, async () => {
        const made = await from.do('make', { kind }), n = to.events.length, t = Date.now();
        await from.send({ send_files: [made.path] });
        const got = await to.wait((e) => e.type === 'received', 'file', 120, n);
        const secs = (Date.now() - t) / 1000;
        same(await to.do('hash', { paths: got.paths, drop: true }), made.hashes);
        if (kind === 50 * MB) return `${Math.round(50 / secs)} MB/s`;
      });
    }
  }

  await check('Copy and paste off: nothing crosses, on: it does again', async () => {
    needsBoard();
    for (const off of [a, b]) {
      await off.send({ clipboard: false });
      await sleep(300);
      for (const [from, to] of ways) {
        const n = to.events.length;
        await from.send({ test_copy: { text: `secret ${randomBytes(6).toString('hex')}` } });
        await sleep(3000);
        if (to.events.slice(n).some((e) => e.type === 'test_board' || e.type === 'clipboard')) throw new Error(`off on ${off.name}, but a copy on ${from.name} reached ${to.name}`);
      }
      await off.send({ clipboard: true });
      await sleep(300);
      for (const [from, to] of ways) await text(from, to);
    }
  });

  const oneFile = async (from, to) => {
    const made = await from.do('make', { kind: 1024 }), n = to.events.length;
    await from.send({ send_files: [made.path] });
    same(await to.do('hash', { paths: (await to.wait((e) => e.type === 'received', 'file', 20, n)).paths, drop: true }), made.hashes);
  };
  await check('B killed and started again: A links it by itself', async () => {
    const n = a.events.length;
    await b.do('kill');
    await a.wait((e) => e.type === 'devices' && !e.devices.some((d) => d.controlling), 'notice of the lost link', 20, n);
    const m = a.events.length, k = b.events.length, t = Date.now();
    await ready(b);
    await a.wait(linked('controlling'), 'new link', 60, m);
    const secs = Math.round((Date.now() - t) / 1000);
    if (b.events.slice(k).some((e) => e.type === 'pair')) throw new Error('asked to pair again');
    await oneFile(a, b);
    return `back after ${secs} s`;
  });
  await check('A killed and started again: links without a new code', async () => {
    const n = b.events.length;
    await a.do('kill');
    await b.wait((e) => e.type === 'devices' && !e.devices.some((d) => d.controlledBy), 'notice of the lost link', 20, n);
    await ready(a);
    await link(false);
    await oneFile(b, a);
  });
  return results;
}

function table(rows) {
  const w = [0, 1, 2].map((i) => Math.max(...rows.map((r) => r[i].length)));
  console.log(rows.map((r) => `${r[0].padEnd(w[0])}  ${r[1].padEnd(w[1])}  ${r[2].padStart(w[2])}  ${r[3]}`.trimEnd()).join('\n'));
  const count = (k) => rows.filter((r) => r[1] === k).length;
  console.log(`\n${count('PASS')} passed, ${count('FAIL')} failed, ${count('SKIP')} skipped (not tested).`);
  return count('FAIL') ? 1 : 0;
}

const USAGE = `node e2e.mjs --engine <iswitch-engine> [--port-a 48101] [--port-b 48102]
node e2e.mjs --engine <iswitch-engine> --b "<command that runs 'e2e.mjs side' on the other computer>" --b-addr <host:port>`;

async function main() {
  const [first, ...rest] = process.argv.slice(2);
  if (first === 'side') return side(rest[0], Number(rest[1]));
  const args = process.argv.slice(2), opt = {};
  for (let i = 0; i < args.length; i += 2) {
    if (!['--engine', '--port-a', '--port-b', '--b', '--b-addr'].includes(args[i]) || !args[i + 1]) { console.error(USAGE); process.exit(2); }
    opt[args[i].slice(2)] = args[i + 1];
  }
  if (!opt.engine || !existsSync(opt.engine) || !!opt.b !== !!opt['b-addr']) { console.error(USAGE); process.exit(2); }
  const portB = opt['port-b'] ?? '48102';
  const local = (port) => spawn(process.execPath, [fileURLToPath(import.meta.url), 'side', opt.engine, port], { stdio: ['pipe', 'pipe', 'inherit'] });
  const a = new Side('A', local(opt['port-a'] ?? '48101'));
  const b = new Side('B', opt.b ? spawn(opt.b, { shell: true, stdio: ['pipe', 'pipe', 'inherit'] }) : local(portB));
  let code = 1;
  try { code = table(await run({ a, b, addr: opt['b-addr'] ?? `127.0.0.1:${portB}` })); } finally {
    for (const s of [a, b]) s.child.stdin.end(); // each side stops its engine and deletes its folder
    await Promise.all([a, b].map((s) => s.child.exitCode !== null || Promise.race([new Promise((r) => s.child.on('exit', r)), sleep(5000)])));
  }
  process.exit(code);
}
main().catch((e) => { console.error(e.message); process.exit(1); });
