const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function pendingEmailAnswer(');
const end = source.indexOf('function clearPendingDraft(', start);
assert.ok(start >= 0 && end > start);
const countStart = source.indexOf('function unreadableDocumentCount(');
const countEnd = source.indexOf('async function refresh()', countStart);
const documentStatus = source.slice(countStart, countEnd);

function element(tag, text = '') {
  return {
    tag, text, children: [], events: {},
    append(...items) { this.children.push(...items); },
    prepend(...items) { this.children.unshift(...items); },
    replaceChildren(...items) { this.children = items; },
    addEventListener(type, fn) { this.events[type] = fn; },
    setAttribute() {}, scrollIntoView() {}, focus() {},
    get firstChild() { return this.children[0]; },
    isConnected: true,
  };
}

const job = {id: 'selected', title: 'Engineer', employer: 'Example'};
const saved = {task: 'first', job: job.id};
const next = {task: 'second', job: 'another'};
const key = 'waypoint-email-answer';

function fixture(status, readContext, readReviews) {
  const values = new Map([[key, JSON.stringify(saved)]]);
  const calls = [], notices = [], panel = element('div');
  const context = {
    document: {querySelector: () => panel, createElement: element},
    activeJobId: job.id,
    Option: class { constructor(text, value) { Object.assign(this, {text, value, children: []}); } },
    element, setWorkspaceView() {}, showAnswerEvidence() {}, bindDraftEvidence() {},
    notify: text => notices.push(text),
    sessionStorage: {
      getItem: item => values.get(item) || null,
      setItem: (item, value) => values.set(item, value),
      removeItem: item => values.delete(item),
    },
    api: async (path, body) => {
      calls.push([path, JSON.parse(JSON.stringify(body))]);
      if (path === '/api/email-draft/context') return readContext(body.id);
      if (path === '/api/documents/visual-review-candidates') return readReviews(body);
      assert.equal(path, '/api/email-answer/status');
      return status(values);
    },
  };
  context.readWorkspace = context.api;
  vm.runInNewContext(documentStatus + source.slice(start, end), context);
  function nodes(parent = panel) { return [parent, ...parent.children.flatMap(child => nodes(child))]; }
  return {context, values, calls, notices, nodes};
}

async function run(status, contextJob = job) {
  const view = fixture(status, () => ({job: contextJob, documents: []}));
  await view.context.recoverEmailAnswer();
  await new Promise(resolve => setImmediate(resolve));
  return view;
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

  const other = {id: 'another', title: 'Analyst', employer: 'Second company'};
  let release;
  const delayed = new Promise(resolve => { release = resolve; });
  const race = fixture(() => { throw new Error('unexpected status request'); }, id => id === job.id ? delayed : {
    job: other,
    documents: [{id: 'renamed', name: 'Current résumé.PDF'}, {id: 'notes', name: 'Private notes.txt'}],
    unreadable_documents: 2,
  });
  const older = race.context.recoverEmailAnswer();
  race.context.activeJobId = other.id;
  await race.context.showEmailDraft(other);
  release({job, documents: [{id: 'removed', name: 'Previous résumé.pdf'}], unreadable_documents: 9});
  await older;
  assert.deepEqual(race.calls, [
    ['/api/email-draft/context', {id: job.id}],
    ['/api/email-draft/context', {id: other.id}],
  ]);
  assert.equal(race.values.get(key), JSON.stringify(saved));
  assert.ok(race.nodes().some(node => node.text === 'Email application: Analyst · Second company'));
  assert.ok(race.nodes().some(node => node.text === 'Current résumé.PDF'));
  assert.ok(race.nodes().some(node => node.text === '2 saved documents could not be read.'));
  assert.ok(!race.nodes().some(node => node.text === '9 saved documents could not be read.'));
  assert.ok(!race.nodes().some(node => ['Previous résumé.pdf', 'Private notes.txt'].includes(node.text)));

  const staleContact = fixture(() => { throw new Error('unexpected status request'); }, () => ({
    job: {...job, content_hash: 'current'}, documents: [],
  }));
  await staleContact.context.showEmailDraft({...job, content_hash: 'old'}, {suggestedRecipient: 'jobs@example.test'});
  assert.match(staleContact.notices[0], /saved listing changed/);
  assert.ok(!staleContact.nodes().some(node => node.name === 'recipient'));

  const invalid = fixture(() => { throw new Error('unexpected status request'); }, () => ({
    job, documents: [], unreadable_documents: -1,
  }));
  await invalid.context.showEmailDraft(job);
  assert.match(invalid.notices[0], /Invalid document library count/);
  assert.ok(!invalid.nodes().some(node => node.name === 'recipient'));

  const many = fixture(() => { throw new Error('unexpected status request'); }, () => null, () => ({reviews: []}));
  const picker = element('form');
  const library = Array.from({length: 111}, (_, index) => ({id: `pdf-${index}`, name: `Saved file ${index}.pdf`}));
  const choices = many.context.emailAttachmentPicker(picker, job, library);
  const controls = () => many.nodes(picker).filter(node => node.type === 'checkbox' && node.value?.startsWith('pdf-'));
  const choose = async index => {
    const control = controls().find(node => node.value === `pdf-${index}`);
    control.checked = true;
    await control.events.change();
  };
  const find = name => many.nodes(picker).find(node => node.text === name);
  assert.equal(controls().length, 50);
  find('Next PDFs').events.click();
  await choose(55);
  assert.equal(controls().length, 51);
  find('Previous PDFs').events.click();
  await choose(0);
  const filter = many.nodes(picker).find(node => node.type === 'search');
  filter.value = 'file 110';
  filter.events.input();
  await choose(110);
  assert.deepEqual(Array.from(choices(), item => item.box.value), ['pdf-0', 'pdf-55', 'pdf-110']);
  assert.ok(find('No available PDFs match this search.'));
  filter.value = '';
  filter.events.input();
  await choose(2);
  await choose(1);
  assert.equal(choices().length, 5);
  assert.ok(controls().filter(node => !node.checked).every(node => node.disabled));
  const removed = choices().find(item => item.box.value === 'pdf-55').box;
  removed.checked = false;
  await removed.events.change();
  assert.deepEqual(Array.from(choices(), item => item.box.value), ['pdf-0', 'pdf-1', 'pdf-2', 'pdf-110']);
  assert.ok(controls().filter(node => !node.checked).every(node => !node.disabled));

  const attempt = (id, description) => ({
    attempt_id: id, started_at: 1700000000, status: 'complete', context_current: true,
    report: {complete: true, findings: [{page: 1, issues: [{category: 'Layout', description}]}]},
  });
  let releaseReview;
  const heldReview = new Promise(resolve => { releaseReview = resolve; });
  let secondReads = 0;
  const reviews = fixture(() => { throw new Error('unexpected status request'); }, () => null, body => {
    assert.equal(body.job_id, job.id);
    if (body.document_id === 'first-pdf') return heldReview;
    assert.equal(body.document_id, 'second-pdf');
    if (++secondReads === 1) throw new Error('Temporary review read error');
    return {reviews: [attempt('second-review', 'Second PDF finding')]};
  });
  const form = element('form');
  const firstPdf = reviews.context.emailAttachment(form, job, {id: 'first-pdf', name: 'First.pdf'});
  const secondPdf = reviews.context.emailAttachment(form, job, {id: 'second-pdf', name: 'Second.pdf'});
  firstPdf.box.checked = true;
  const pendingReview = firstPdf.box.events.change();
  firstPdf.box.checked = false;
  await firstPdf.box.events.change();
  secondPdf.box.checked = true;
  await secondPdf.box.events.change();
  assert.equal(secondPdf.reviews.disabled, true);
  const retryReview = reviews.nodes(form).find(node => node.text === 'Retry linked PDF reviews');
  let retryFocused = false;
  secondPdf.box.focus = () => { retryFocused = true; };
  retryReview.events.click();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(retryFocused, true);
  assert.equal(secondPdf.reviews.disabled, false);
  assert.deepEqual(secondPdf.reviews.children.map(option => option.value), ['', 'second-review']);
  secondPdf.reviews.value = 'second-review';
  secondPdf.reviews.events.change();
  assert.equal(secondPdf.ack.checked, false);
  secondPdf.ack.checked = true;
  releaseReview({reviews: [attempt('first-review', 'Older PDF finding')]});
  await pendingReview;
  assert.equal(firstPdf.reviews.disabled, true);
  assert.deepEqual(firstPdf.reviews.children.map(option => option.value), ['']);
  assert.equal(secondPdf.ack.checked, true);
  assert.ok(reviews.nodes(form).some(node => node.text.includes('Second PDF finding')));
  assert.ok(!reviews.nodes(form).some(node => node.text.includes('Older PDF finding')));
  console.log('Email recovery, task ownership, retry and explicit use passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
