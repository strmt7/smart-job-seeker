const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function pendingEmailAnswer(');
const end = source.indexOf('function clearPendingDraft(', start);
assert.ok(start >= 0 && end > start);

function element(tag, text = '') {
  return {
    tag, text, children: [], events: {},
    append(...items) { this.children.push(...items); },
    replaceChildren(...items) { this.children = items; },
    addEventListener(type, fn) { this.events[type] = fn; },
    setAttribute() {}, scrollIntoView() {}, focus() {},
    isConnected: true,
  };
}

const job = {id: 'selected', title: 'Engineer', employer: 'Example'};
const saved = {task: 'first', job: job.id};
const next = {task: 'second', job: 'another'};
const key = 'waypoint-email-answer';

async function run(status, contextJob = job) {
  const values = new Map([[key, JSON.stringify(saved)]]);
  const calls = [], notices = [], panel = element('div');
  const context = {
    document: {querySelector: () => panel, createElement: element},
    element, setWorkspaceView() {}, showAnswerEvidence() {}, bindDraftEvidence() {},
    notify: text => notices.push(text),
    sessionStorage: {
      getItem: item => values.get(item) || null,
      setItem: (item, value) => values.set(item, value),
      removeItem: item => values.delete(item),
    },
    api: async (path, body) => {
      calls.push([path, JSON.parse(JSON.stringify(body))]);
      if (path === '/api/email-draft/context') return {job: contextJob, documents: []};
      assert.equal(path, '/api/email-answer/status');
      return status(values);
    },
  };
  vm.runInNewContext(source.slice(start, end), context);
  await context.recoverEmailAnswer();
  await new Promise(resolve => setImmediate(resolve));
  function nodes(parent = panel) { return [parent, ...parent.children.flatMap(child => nodes(child))]; }
  return {values, calls, notices, nodes};
}

(async () => {
  const result = {status: 'complete', session_id: job.id, selector: 'email_body', answer: {text: 'Fictional answer', sources: []}};
  const current = await run(values => { values.set(key, JSON.stringify(next)); return result; });
  assert.deepEqual(current.calls, [
    ['/api/email-draft/context', {id: job.id}],
    ['/api/email-answer/status', {task_id: saved.task, job_id: job.id, title: job.title, employer: job.employer}],
  ]);
  assert.equal(current.values.get(key), JSON.stringify(next));
  assert.ok(current.nodes().some(node => node.text === result.answer.text));
  const message = current.nodes().find(node => node.name === 'message');
  assert.equal(message.value, '');
  current.nodes().find(node => node.text === 'Use this email draft').events.click();
  assert.equal(message.value, result.answer.text);

  for (const mismatch of [{session_id: 'another'}, {selector: '#question'}]) {
    const wrong = await run(() => ({...result, ...mismatch}));
    assert.ok(wrong.nodes().some(node => node.text.includes('different job or question')));
    assert.ok(!wrong.nodes().some(node => node.text === result.answer.text));
  }
  let tries = 0;
  const retry = await run(() => {
    if (++tries === 1) throw new Error('Try again shortly');
    return result;
  });
  assert.equal(retry.values.get(key), JSON.stringify(saved));
  await retry.nodes().find(node => node.textContent === 'Retry email draft').events.click();
  assert.equal(retry.values.has(key), false);
  assert.ok(retry.nodes().some(node => node.text === result.answer.text));

  const missing = await run(() => { throw new Error('unexpected status request'); }, null);
  assert.equal(missing.calls.length, 1);
  assert.equal(missing.values.has(key), false);
  assert.match(missing.notices[0], /job.*unavailable/);
  console.log('Email recovery, task ownership, retry and explicit use passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
