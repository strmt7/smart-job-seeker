const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let recaptureFollowing');
const end = source.indexOf('function checkboxEvidenceControl(', start);
assert.ok(start >= 0 && end > start);

const prefix = '/api/form/recapture-';
const key = 'waypoint-form-recapture';
const seen = 'waypoint-form-recapture-seen';
const receipt = {task: 'capture', session: 'session'};
const complete = {status: 'complete', session_id: 'session', captured: true,
  fields_verified: true, attachments_verified: true, page_verified: true,
  context_current: true, event_saved: true};
const active = {active: true, task_id: 'capture', session_id: 'session'};
const last = {active: false, last: {task_id: 'capture', session_id: 'session'}};
const idle = {active: false};

function fixture(replies) {
  const saved = new Map(), calls = [], mounted = [], notices = [];
  let reviewChecks = 0;
  const element = (tag, text = '') => ({
    tag, text, children: [], listeners: {}, isConnected: false,
    setAttribute() {},
    append(...items) { this.children.push(...items); },
    replaceChildren(...items) { this.children = items; },
    addEventListener(name, fn) { this.listeners[name] = fn; },
  });
  const context = vm.createContext({element, document: {querySelector: () => ({before(output) {
    output.isConnected = true;
    mounted.push(output);
  }})}, sessionStorage: {getItem: name => saved.get(name) || null,
    setItem: (name, value) => saved.set(name, value), removeItem: name => saved.delete(name)},
  setTimeout: fn => fn(), recoverReviewSession: async () => { reviewChecks++; },
  notify: message => notices.push(message), api: async (route, body) => {
    calls.push({route: route.slice(prefix.length), body});
    assert.ok(route.startsWith(prefix));
    assert.ok(replies.length, route);
    const next = replies.shift();
    if (next instanceof Error) throw next;
    return typeof next === 'function' ? next(saved) : next;
  }});
  const {create, recover} = vm.runInContext(`${source.slice(start, end)}
    ({create: recaptureControl, recover: recoverFormRecapture})`, context);
  const box = create('session');
  const [button, , output] = box.children;
  return {saved, calls, mounted, output, notices, recover, click: () => button.listeners.click(),
    get reviewChecks() { return reviewChecks; }, routes: () => calls.map(call => call.route)};
}

test('captures the exact current session and renders the verified outcome', async () => {
  const f = fixture([idle, {task_id: 'capture'}, {status: 'running'}, complete]);
  await f.click();
  assert.deepEqual(f.routes(), ['pending', 'start', 'status', 'status']);
  assert.equal(f.calls[1].body.session_id, 'session');
  assert.equal(f.calls[2].body.task_id, 'capture');
  assert.ok(f.output.children.some(node => node.text.includes('does not prove correctness or submission')));
  assert.equal(f.saved.has(key), false);
  assert.equal(f.saved.get(seen), 'capture');
  assert.equal(f.reviewChecks, 1);
});

test('a lost start acknowledgement never polls without an ID or starts the capture twice', async () => {
  for (const acknowledgement of [{}, {task_id: ' '}, Error('Lost start response')]) {
    const f = fixture([idle, acknowledgement, active, complete]);
    await f.click();
    assert.deepEqual(f.routes(), ['pending', 'start']);
    assert.equal(f.saved.has(key), false);
    await f.click();
    assert.deepEqual(f.routes(), ['pending', 'start', 'pending', 'status']);
    assert.equal(f.calls[3].body.task_id, 'capture');
    assert.equal(f.saved.get(seen), 'capture');
  }
});

test('startup recovery keeps the exact receipt after incomplete or unrelated status and offers a retry', async () => {
  for (const reply of [{}, {...complete, captured: undefined}, {...complete, session_id: 'other'}]) {
    const f = fixture([reply, complete]);
    f.saved.set(key, JSON.stringify(receipt));
    await f.recover();
    assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
    assert.equal(f.saved.has(seen), false);
    const output = f.mounted[0];
    const retry = output.children.find(node => node.tag === 'button');
    assert.equal(retry?.text, 'Retry page capture status');
    await retry.listeners.click();
    assert.deepEqual(f.routes(), ['status', 'status']);
    assert.equal(f.saved.has(key), false);
    assert.equal(f.saved.get(seen), 'capture');
  }
});

test('a recorded uncertain result is collected once and leaves manual review guidance', async () => {
  const f = fixture([{status: 'uncertain', session_id: 'session', error: 'Inspect the page manually.'}]);
  f.saved.set(key, JSON.stringify(receipt));
  await f.recover();
  assert.equal(f.saved.has(key), false);
  assert.equal(f.saved.get(seen), 'capture');
  const [output, retry] = f.mounted[0].children;
  assert.match(output.children[0].text, /Inspect the page manually/);
  assert.equal(retry.hidden, true);
});

test('a missing task cannot erase a different receipt and the owner is checked before release', async () => {
  const replacement = {task: 'new-task', session: 'new-review'};
  const f = fixture([saved => {
    saved.set(key, JSON.stringify(replacement));
    throw Error('Recapture not found');
  }]);
  f.saved.set(key, JSON.stringify(receipt));
  await f.recover();
  assert.deepEqual(JSON.parse(f.saved.get(key)), replacement);
  assert.equal(f.reviewChecks, 1);
});

test('the owner can recover an unseen completed capture without starting another', async () => {
  const f = fixture([last, complete, last]);
  await f.recover();
  await f.recover();
  assert.deepEqual(f.routes(), ['pending', 'status', 'pending']);
  assert.equal(f.saved.get(seen), 'capture');
});

test('an old completed capture for a different review does not block a new capture', async () => {
  const previous = {active: false, last: {task_id: 'old-capture', session_id: 'old-review'}};
  const f = fixture([previous, {task_id: 'capture'}, complete]);
  await f.click();
  assert.deepEqual(f.routes(), ['pending', 'start', 'status']);
  assert.equal(f.saved.get(seen), 'capture');
});

test('a second capture action shares the admission check already in progress', async () => {
  let finishLookup;
  const f = fixture([() => new Promise(resolve => { finishLookup = resolve; }), {task_id: 'capture'}, complete]);
  const first = f.click();
  await f.click();
  assert.deepEqual(f.routes(), ['pending']);
  finishLookup(idle);
  await first;
  assert.deepEqual(f.routes(), ['pending', 'start', 'status']);
});

test('a malformed owner or a different active review cannot admit another capture', async () => {
  for (const response of [{}, {...active, task_id: ''}, {...active, session_id: 'other'}]) {
    const f = fixture([response]);
    await f.click();
    assert.deepEqual(f.routes(), ['pending']);
    assert.equal(f.saved.has(key), false);
  }
});
