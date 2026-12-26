#!/usr/bin/env node
// Checks the kit itself: a stand-in for iswitch-engine that speaks its JSON and passes copies on by path, on this
// computer only. FAKE=corrupt damages what arrives, FAKE=leaky ignores "clipboard off": the kit must call both FAIL.
import { appendFileSync, cpSync, existsSync, mkdirSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { connect, createServer } from 'node:net';
import { basename, join } from 'node:path';
import { createInterface } from 'node:readline';

const arg = (k) => process.argv[process.argv.indexOf(k) + 1];
if (!process.argv.includes('--json')) { console.error('usage: fake-engine --json --test <dir> --port <port>'); process.exit(2); }
const dir = arg('--test'), port = Number(arg('--port')), pairedFile = join(dir, 'paired');
const say = (v) => console.log(JSON.stringify(v));
let peer = null, dialled = null, clip = true, n = 0;

const put = (path, into) => {
  mkdirSync(into, { recursive: true });
  const to = join(into, basename(path));
  cpSync(path, to, { recursive: true });
  if (process.env.FAKE === 'corrupt') appendFileSync(statSync(to).isDirectory() ? join(to, 'empty.txt') : to, 'x');
  return to;
};
const files = (p) => (statSync(p).isDirectory() ? readdirSync(p).flatMap((x) => files(join(p, x))) : [p]);
const send = (m) => peer?.write(`${JSON.stringify(m)}\n`);
function use(sock, key) {
  const devices = (on) => say({ type: 'devices', devices: [{ id: 'x', name: 'other', controlling: on && key === 'controlling', controlledBy: on && key === 'controlledBy' }] });
  const link = () => { peer = sock; writeFileSync(pairedFile, ''); devices(true); };
  createInterface({ input: sock }).on('line', (line) => {
    const m = JSON.parse(line), from = 'other', off = !clip && process.env.FAKE !== 'leaky';
    if (m.drop) say({ type: 'received', from, paths: m.drop.flatMap((p) => files(put(p, join(dir, 'drop')))) });
    else if (!off && m.text) { say({ type: 'test_board', text: m.text }); say({ type: 'clipboard', from, what: 'text', count: 1 }); }
    else if (!off && m.png) { say({ type: 'test_board', png: put(m.png, join(dir, `clipboard${++n}`)) }); say({ type: 'clipboard', from, what: 'picture', count: 1 }); }
    else if (!off && m.files) { say({ type: 'test_board', files: m.files.map((p) => put(p, join(dir, `clipboard${++n}`))) }); say({ type: 'clipboard', from, what: 'files', count: 1 }); }
  });
  sock.on('error', () => {}).on('close', () => { peer = null; devices(false); if (key === 'controlling') setTimeout(dial, 200); });
  if (existsSync(pairedFile)) link(); else { say({ type: 'pair', code: '123456', name: 'other' }); accept = link; }
}
let accept = null;
const dial = () => { const s = connect(dialled.port, dialled.host, () => use(s, 'controlling')).on('error', () => peer || s.listenerCount('close') || setTimeout(dial, 200)); };
createServer((s) => use(s, 'controlledBy')).listen(port, '127.0.0.1', () => say({ type: 'ready', name: `fake ${port}`, board: true }));
createInterface({ input: process.stdin }).on('line', (line) => {
  const c = JSON.parse(line);
  if (c.connect_addr) { const [host, p] = c.connect_addr.split(':'); dialled = { host, port: Number(p) }; dial(); }
  else if (c.pair) accept?.();
  else if ('clipboard' in c) clip = c.clipboard;
  else if (c.send_files) send({ drop: c.send_files });
  else if (c.test_copy && (clip || process.env.FAKE === 'leaky')) send(c.test_copy);
}).on('close', () => process.exit(0));
