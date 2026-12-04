const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/workspace-opening.js', 'utf8');
const flush = () => new Promise(setImmediate);

function fixture() {
  const title = {textContent: ''}, status = {textContent: ''}, handlers = {}, requests = [], redirects = [];
  const retry = {hidden: true, disabled: true, addEventListener(type, listener) { handlers[type] = listener; }};
  const timers = new Map();
  let nextTimer = 0;
  const nodes = {'#workspace-opening-title': title, '#workspace-opening-status': status, '#workspace-opening-retry': retry};
  vm.runInNewContext(source, {
    document: {querySelector: selector => nodes[selector]},
    location: {hash: '', replace: path => redirects.push(path)},
    sessionStorage: {getItem: () => 'a'.repeat(64)},
    addEventListener(type, listener) { handlers[type] = listener; },
    setTimeout(callback) { const id = ++nextTimer; timers.set(id, callback); return id; },
    clearTimeout: id => timers.delete(id),
    AbortSignal,
    fetch(path, options) {
      return new Promise(resolve => requests.push({path, method: options.method || 'GET', resolve}));
    },
  });
  return {title, status, retry, timers, requests, redirects,
    event(type, details = {}) { handlers[type]?.(details); },
    async reply(index, payload) { requests[index].resolve({ok: true, json: async () => payload}); await flush(); },
  };
}

test('returning to a cached opening page restarts the polling that pagehide stopped', async () => {
  const page = fixture();
  await page.reply(0, {status: 'opening'});
  assert.equal(page.timers.size, 1);
  page.event('pagehide', {persisted: true});
  assert.equal(page.timers.size, 0);
  page.event('pageshow', {persisted: true});
  assert.equal(page.requests.length, 2);
  assert.equal(page.requests[1].path, '/api/workspace/status');
  await page.reply(1, {status: 'ready'});
  assert.deepEqual(page.redirects, ['/']);
});

test('a reply started before pagehide cannot replace the restored page state', async () => {
  const page = fixture();
  page.event('pagehide', {persisted: true});
  page.event('pageshow', {persisted: true});
  assert.equal(page.requests.length, 2);
  await page.reply(1, {status: 'failed', error: 'Current failure'});
  await page.reply(0, {status: 'ready'});
  assert.equal(page.status.textContent, 'Current failure');
  assert.equal(page.retry.disabled, false);
  assert.deepEqual(page.redirects, []);
});

test('restoring the page during a retry checks status without sending a second retry', async () => {
  const page = fixture();
  await page.reply(0, {status: 'failed', error: 'First failure'});
  page.event('click');
  assert.equal(page.requests[1].method, 'POST');
  page.event('pagehide', {persisted: true});
  page.event('pageshow', {persisted: true});
  assert.deepEqual(page.requests.map(({method, path}) => [method, path]), [
    ['GET', '/api/workspace/status'], ['POST', '/api/workspace/retry'], ['GET', '/api/workspace/status'],
  ]);
  await page.reply(1, {status: 'failed', error: 'Old reply'});
  await page.reply(2, {status: 'opening'});
  assert.equal(page.title.textContent, 'Opening your workspace');
  assert.equal(page.retry.disabled, true);
  assert.equal(page.timers.size, 1);
});

test('the initial pageshow event leaves a single status request in flight', () => {
  const page = fixture();
  page.event('pageshow', {persisted: false});
  assert.equal(page.requests.length, 1);
});
