#!/usr/bin/env node
// Hydrav <-> Node worker. Handles sync and async (Promise) results.
const readline = require('readline');
const allow = new Set((process.argv[2] || '').split(',').filter(Boolean));
const cache = new Map();

function load(name) {
  if (allow.size && !allow.has(name)) throw new Error(`package '${name}' is not allowed`);
  if (!cache.has(name)) cache.set(name, require(name));
  return cache.get(name);
}
const send = (o) => process.stdout.write(JSON.stringify(o) + '\n');

readline.createInterface({ input: process.stdin }).on('line', (line) => {
  if (!line.trim()) return;
  let id = 0;
  try {
    const req = JSON.parse(line);
    id = req.id;
    let parent = load(req.mod), fn = parent;
    for (const p of req.fn.split('.')) { parent = fn; fn = fn[p]; }
    if (typeof fn !== 'function') throw new Error(`${req.fn} is not a function`);
    Promise.resolve(fn.apply(parent, req.args || []))
      .then(v => send({ id, ok: true, value: v === undefined ? null : v }))
      .catch(e => send({ id, ok: false, error: String((e && e.message) || e) }));
  } catch (e) {
    send({ id, ok: false, error: String((e && e.message) || e) });
  }
});