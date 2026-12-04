const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const checkboxStart = source.indexOf('function checkboxEvidenceControl(');
const helperStart = source.indexOf('const formAnswerKey');
const controlEnd = source.indexOf('function formFieldManualNotice(', checkboxStart);
const recoveryStart = source.indexOf('async function recoverFormAnswer(');
const recoveryEnd = source.indexOf('void recoverFormAnswer()', recoveryStart);
assert.ok(checkboxStart >= 0 && controlEnd > checkboxStart && recoveryStart >= 0 && recoveryEnd > recoveryStart);

const key = 'waypoint-form-answer';
const field = {selector: '#skill', label: 'Experience — Rust'};
const requestId = 'b-0123456789abcdef0123456789abcdef';
const receipt = {task: `form-answer-${requestId}`, session: 'session', selector: field.selector, label: field.label};
const acknowledgement = {task_id: receipt.task};
const complete = {status: 'complete', session_id: 'session', selector: field.selector,
  provenance_available: false, answer: {text: 'Relevant experience requires review.', sources: ['Fictional qualification']}};

function fixture(replies) {
  const calls = [], saved = new Map(), mounted = [];
  const element = (tag, text = '') => ({
    tag, text, children: [], listeners: {},
    setAttribute() {},
    append(...nodes) { this.children.push(...nodes); },
    replaceChildren(...nodes) { this.children = nodes; },
    addEventListener(name, fn) { this.listeners[name] = fn; },
  });
  const context = {element, showAnswerEvidence() {}, setWorkspaceView() {}, newDraftRequestId: () => requestId,
    document: {querySelector: () => ({before: node => mounted.push(node)})}, setTimeout: fn => fn(),
    sessionStorage: {getItem: name => saved.get(name) || null,
      setItem: (name, value) => saved.set(name, value), removeItem: name => saved.delete(name)},
    api: async (path, body) => {
      calls.push({path, body});
      assert.ok(replies.length, path);
      const response = replies.shift();
      if (response instanceof Error) throw response;
      return typeof response === 'function' ? response(saved) : response;
    },
  };
  const {create, recover} = vm.runInNewContext(`${source.slice(helperStart < 0 ? checkboxStart : helperStart, controlEnd)}
    ${source.slice(recoveryStart, recoveryEnd)}
    ({create: checkboxEvidenceControl, recover: recoverFormAnswer})`, context);
  const [button, output] = create('session', field).children;
  return {click: () => button.listeners.click(), output, recover, mounted, calls, saved,
    routes: () => calls.map(call => call.path.replace('/api/form/answer-', '')),
    message: () => output.children.map(node => node.text).join(' ')};
}

test('checkbox evidence shows its advice and leaves the checkbox untouched', async () => {
  const f = fixture([acknowledgement, complete, acknowledgement,
    {status: 'failed', error: 'The model returned no answer; review this question manually'}]);
  await f.click();
  assert.deepEqual(f.routes(), ['start', 'status']);
  assert.match(f.message(), /does not select or fill the checkbox/);
  assert.match(f.message(), /Fictional qualification/);
  assert.equal(f.saved.size, 0);
  await f.click();
  assert.match(f.message(), /does not establish that you lack the qualification/);
  assert.equal(f.saved.size, 0);
});

test('an incomplete or unrelated answer reply keeps the exact task for the same field', async () => {
  for (const reply of [{}, {...complete, selector: '#other'}, {...complete, answer: {text: 'Partial'}}]) {
    const f = fixture([acknowledgement, reply, complete]);
    await f.click();
    assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
    assert.doesNotMatch(f.message(), /Relevant experience/);
    await f.click();
    assert.deepEqual(f.routes(), ['start', 'status', 'status']);
    assert.equal(f.calls[1].body.task_id, receipt.task);
    assert.equal(f.calls[2].body.task_id, receipt.task);
    assert.match(f.message(), /Fictional qualification/);
    assert.equal(f.saved.size, 0);
  }
});

test('a missing, interrupted or unrelated start acknowledgement collects the preassigned task', async () => {
  for (const reply of [{}, Error('Connection ended after acceptance'), {task_id: 'unrelated'},
    Object.assign(Error('Start timed out'), {httpStatus: 408})]) {
    const f = fixture([saved => {
      assert.deepEqual(JSON.parse(saved.get(key)), receipt);
      if (reply instanceof Error) throw reply;
      return reply;
    }, complete]);
    await f.click();
    assert.deepEqual(f.routes(), ['start', 'status']);
    assert.equal(f.calls[0].body.request_id, requestId);
    assert.equal(f.calls[1].body.task_id, receipt.task);
    assert.equal(f.calls[1].body.session_id, receipt.session);
    assert.equal(f.calls[1].body.selector, receipt.selector);
    assert.equal(f.saved.size, 0);
    assert.match(f.message(), /Fictional qualification/);
  }
});

test('a definitive start refusal clears its receipt and makes no status request', async () => {
  const f = fixture([Object.assign(Error('Form session expired'), {httpStatus: 400})]);
  await f.click();
  assert.deepEqual(f.routes(), ['start']);
  assert.equal(f.saved.size, 0);
  assert.match(f.message(), /Form session expired/);
});

test('an uncertain start with no admitted task keeps the original error and clears its receipt', async () => {
  const f = fixture([Object.assign(Error('Workspace is busy'), {httpStatus: 503}), Error('Answer draft not found')]);
  await f.click();
  assert.deepEqual(f.routes(), ['start', 'status']);
  assert.equal(f.saved.size, 0);
  assert.match(f.message(), /Workspace is busy/);
});

test('the restored tab can retry a legacy answer receipt with no duplicate start', async () => {
  const f = fixture([{}, complete]);
  const saved = {task: 'task', label: field.label};
  f.saved.set(key, JSON.stringify(saved));
  await f.recover();
  assert.deepEqual(JSON.parse(f.saved.get(key)), saved);
  const panel = f.mounted[0];
  await panel.children.find(node => node.text === 'Retry answer status').listeners.click();
  assert.deepEqual(f.routes(), ['status', 'status']);
  assert.equal(f.saved.has(key), false);
  assert.ok(panel.children.some(node => /has not been filled/.test(node.text)));
  assert.ok(panel.children.every(node => node.tag !== 'button'));
});

test('a missing answer task does not clear a newer receipt', async () => {
  const replacement = {...receipt, task: 'other-task'};
  const f = fixture([saved => {
    saved.set(key, JSON.stringify(replacement));
    throw Error('Answer draft not found');
  }]);
  f.saved.set(key, JSON.stringify(receipt));
  await f.recover();
  assert.deepEqual(JSON.parse(f.saved.get(key)), replacement);
});
