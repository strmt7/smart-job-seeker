const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const declaration = name => {
  const text = source.match(new RegExp(`^function ${name}\\([^]*?^}`, 'm'))?.[0];
  assert.ok(text, name);
  return text;
};

function element(tag, text = '', className = '') {
  return {
    tag, textContent: text, className, dataset: {}, attributes: {}, children: [], classList:{add() {}}, get childNodes() { return this.children; }, events: {}, disabled: false,
    append(...nodes) { this.children.push(...nodes); },
    replaceChildren(...nodes) { this.children = nodes; },
    setAttribute(name, value) { this.attributes[name] = value; },
    getAttribute(name) { return this.attributes[name] ?? null; },
    removeAttribute(name) { delete this.attributes[name]; },
    remove() {},
    addEventListener(name, handler) { this.events[name] = handler; },
  };
}

test('lazy archive reads keep their own focusable control and suppress duplicate activation', async () => {
  const append = vm.runInNewContext(`(${declaration('appendAttemptReadControl')})`, {element});
  const entry = element('div');
  const awaiting = [], requests = [];
  const reader = id => panel => {
    const pending = Promise.withResolvers();
    requests.push({id, panel}); awaiting.push(pending);
    return pending.promise;
  };
  append(entry, 'View review summary', reader('first'));
  append(entry, 'View review summary', reader('second'));
  const [first, firstPanel, second, secondPanel] = entry.children;
  assert.equal(first.type, 'button');
  assert.equal(first.className, 'attempt-read-control');
  const a = first.events.click();
  await first.events.click();
  assert.equal(first.disabled, false);
  assert.equal(first.attributes['aria-disabled'], 'true');
  assert.equal(firstPanel.attributes['aria-busy'], 'true');
  assert.equal(second.attributes['aria-disabled'], undefined);
  const b = second.events.click();
  assert.deepEqual(requests.map(row => row.id), ['first', 'second']);
  assert.equal(requests[0].panel, firstPanel);
  assert.equal(requests[1].panel, secondPanel);
  awaiting[1].resolve(); await b;
  assert.equal(second.attributes['aria-disabled'], undefined);
  assert.equal(secondPanel.attributes['aria-busy'], undefined);
  assert.equal(first.attributes['aria-disabled'], 'true');
  awaiting[0].reject(new Error('fictional failed read'));
  await assert.rejects(a, /fictional failed read/);
  assert.equal(first.attributes['aria-disabled'], undefined);
  assert.equal(firstPanel.attributes['aria-busy'], undefined);
  const retry = first.events.click();
  assert.deepEqual(requests.map(row => row.id), ['first', 'second', 'first']);
  awaiting[2].resolve(); await retry;
});

async function assertLatestPage(name, route, response) {
  const line = source.match(new RegExp(`^async function ${name}\\([^]*?^}`, 'm'))?.[0];
  assert.ok(line);
  const requests = [];
  const load = vm.runInNewContext(`const attemptPageReadOwners = new WeakMap();\n${declaration('beginAttemptPageRead')}\n${declaration('appendAttemptPageControls')}\n(${line})`, {
    element, document: {createElement: element},
    renderAttemptAnswers(panel, history) { panel.replaceChildren(element('p', history.label)); },
    api(path, body) {
      assert.equal(path, route);
      const pending = Promise.withResolvers();
      requests.push({body, ...pending});
      return pending.promise;
    },
  });
  const panel = element('div');
  const older = load(panel, 'fixture-job', 'fixture-attempt', 4);
  const newer = load(panel, 'fixture-job', 'fixture-attempt', 0);
  assert.deepEqual(requests.map(request => request.body.after), [4, 0]);
  requests[1].resolve(response('fresh', 2)); await newer;
  const newest = JSON.stringify(panel.children);
  requests[0].resolve(response('older', 99)); await older;
  assert.equal(JSON.stringify(panel.children), newest);

  const failing = load(panel, 'fixture-job', 'fixture-attempt', 4);
  const current = load(panel, 'fixture-job', 'fixture-attempt', 0);
  requests[3].resolve(response('fresh', 2)); await current;
  const currentRows = JSON.stringify(panel.children);
  requests[2].reject(new Error('late older failure')); await failing;
  assert.equal(JSON.stringify(panel.children), currentRows);
  assert.ok(requests.every(request => request.body.id === 'fixture-job' && request.body.attempt_id === 'fixture-attempt'));
}

test('late answer history page and late error cannot replace a newer read', async () => {
  await assertLatestPage('loadAttemptAnswers', '/api/attempts/answers', label => ({label}));
});

test('late screenshot page and late error cannot replace a newer read', async () => {
  await assertLatestPage('loadAttemptScreenshots', '/api/attempts/screenshots', (_label, missing) => ({
    items: [], contexts: {}, context_status: 'available', missing_references: missing,
  }));
});

test('same-time archive entries have separate groups and retain exact scoped read identities', async () => {
  const calls = [], readers = [];
  const append = vm.runInNewContext(`(${declaration('appendAttemptHistoryRecord')})`, {
    element,
    appendAttemptCaptureEvidence(entry, job, record) { calls.push(['capture', job.id, record.attempt_id]); },
    appendAttemptReadControl(entry, label, read) { readers.push({entry, label, read}); },
    loadAttemptReviewSummary(panel, job, attempt) { calls.push(['review', job, attempt]); },
    loadAttemptAnswers(panel, job, attempt) { calls.push(['answers', job, attempt]); },
    loadAttemptScreenshots(panel, job, attempt) { calls.push(['screenshots', job, attempt]); },
    appendSavedExportRecheck() {},
  });
  const list = element('div'), job = {id:'fixture-job'};
  const record = {started_at:1750000000,status:'manual_review',folder:'fictional-folder'};
  append(list, job, {...record, attempt_id:'a'}, null, 2, 0);
  append(list, job, {...record, attempt_id:'b'}, null, 2, 1);
  assert.equal(list.children.length, 2);
  assert.deepEqual(list.children.map(entry => entry.attributes.role), ['group', 'group']);
  assert.match(list.children[0].attributes['aria-label'], /^Application record 1 on page 3: .*manual review$/);
  assert.match(list.children[1].attributes['aria-label'], /^Application record 2 on page 3: .*manual review$/);
  assert.equal(list.children[0].children[0].textContent, list.children[1].children[0].textContent);
  assert.deepEqual(readers.map(reader => reader.label), [
    'View review summary', 'View answer history', 'View saved screenshots',
    'View review summary', 'View answer history', 'View saved screenshots',
  ]);
  for (const reader of readers) await reader.read(element('div'));
  assert.deepEqual(calls, [
    ['capture', 'fixture-job', 'a'], ['capture', 'fixture-job', 'b'],
    ['review', 'fixture-job', 'a'], ['answers', 'fixture-job', 'a'], ['screenshots', 'fixture-job', 'a'],
    ['review', 'fixture-job', 'b'], ['answers', 'fixture-job', 'b'], ['screenshots', 'fixture-job', 'b'],
  ]);
});

test('capture evidence keeps unavailable and partial historical observations distinct', () => {
  const scoped = [];
  const append = vm.runInNewContext(`(${declaration('appendAttemptCaptureEvidence')})`, {
    element, listingSnapshotNotice: () => 'Snapshot observation', materialArchiveNotice: () => 'Incomplete material',
    window: {WaypointSourceCopies: {
      savedPageDetails(job, attempt) { scoped.push(['details', job, attempt]); return element('div', 'Saved page'); },
      previewAction(job, attempt) { scoped.push(['preview', job, attempt]); return element('div', 'Preview action'); },
      outlineView(outline, render, options) { scoped.push(['outline', options.jobId, options.attemptId]); return element('div', 'Outline'); },
    }}, api() {}, refresh() {}, state: {documents: []}, showAnswerEvidence() {},
  });
  const entry = element('div');
  append(entry, {id:'fixture-job'}, {attempt_id:'a', status:'manual_review',
    listing_snapshot_comparison:'matches', source_page_copy:{status:'complete', archive_written:true, details_available:true, resources:3},
    page_capture_available:true, page_capture_coverage:'partial', page_capture_files:'unknown',
    followup_capture_available:true, followup_capture_files:'missing_or_inaccessible',
    page_capture_integrity:'partial_match', followup_capture_integrity:'unavailable'});
  assert.deepEqual(scoped, [['details','fixture-job','a'], ['preview','fixture-job','a'], ['outline','fixture-job','a']]);
  const messages = entry.children.map(node => node.textContent);
  assert.match(messages.join('\n'), /3 resource files/);
  assert.match(messages.join('\n'), /original page capture is incomplete/);
  assert.match(messages.join('\n'), /Some follow-up capture files are missing or inaccessible/);
  assert.match(messages.join('\n'), /older unsigned fingerprints/);
  assert.match(messages.join('\n'), /Follow-up capture fingerprints could not be checked/);
});

// Model attachment and focus explicitly: the real compiled-browser qualifier
// also exercises the same controls at desktop and narrow viewport widths.
function focusFixture() {
  const document = {activeElement: null};
  function node(tag, text = '', className = '') {
    const value = element(tag, text, className);
    Object.defineProperty(value, 'parentNode', {value: null, writable: true});
    value.append = function (...nodes) { for (const child of nodes) {
      child.remove(); child.parentNode = this; this.children.push(child);
    }};
    value.remove = function () {
      if (!this.parentNode) return;
      if (this.contains(document.activeElement)) document.activeElement = null;
      this.parentNode.children.splice(this.parentNode.children.indexOf(this), 1);
      this.parentNode = null;
    };
    value.replaceChildren = function (...nodes) {
      for (const child of [...this.children]) child.remove();
      this.append(...nodes);
    };
    value.contains = function (candidate) {
      return this === candidate || this.children.some(child => child.contains(candidate));
    };
    value.matches = function (selector) {
      if (selector === 'button[data-attempt-page]') return this.tag === 'button' && !!this.dataset.attemptPage;
      if (selector === 'button.attempt-read-control') return this.tag === 'button' && this.className === 'attempt-read-control';
      throw Error('Unexpected selector: ' + selector);
    };
    value.querySelectorAll = function (selector) {
      return this.children.flatMap(child => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)]);
    };
    value.focus = function () { document.activeElement = this; };
    Object.defineProperty(value, 'previousElementSibling', {get() {
      return this.parentNode?.children[this.parentNode.children.indexOf(this) - 1] ?? null;
    }});
    return value;
  }
  document.createElement = node;
  return {document, node};
}

async function assertNestedPaging(name, route, response) {
  const {document, node} = focusFixture(), requests = [];
  const sourceFunction = source.match(new RegExp(`^async function ${name}\\([^]*?^}`, 'm'))?.[0];
  assert.ok(sourceFunction);
  const load = vm.runInNewContext(
    `const attemptPageReadOwners = new WeakMap();\n${declaration('beginAttemptPageRead')}\n${declaration('appendAttemptPageControls')}\n(${sourceFunction})`,
    {element: node, document,
      renderAttemptAnswers(panel, history) {
        panel.replaceChildren(node('p', history.label));
        if (history.label === 'broken page') throw Error('Fictional malformed history');
      },
      api(path, body) {
        assert.equal(path, route);
        assert.equal(body.id, 'fixture-job');
        assert.equal(body.attempt_id, 'fixture-attempt');
        const pending = Promise.withResolvers(); requests.push({body, ...pending}); return pending.promise;
      },
    });
  const entry = node('div'), initial = node('button', 'View saved records', 'attempt-read-control'), panel = node('div');
  entry.append(initial, panel);
  const read = (after = 0) => load(panel, 'fixture-job', 'fixture-attempt', after);
  const pager = kind => panel.children.find(child => child.dataset.attemptPage === kind);
  const status = () => panel.children.find(child => child.attributes.role === 'status');
  const reply = (value, cursor) => requests.at(-1).resolve(response(value, cursor));
  const start = read(); reply(11, 4); await start;
  const original = [...panel.children], next = pager('next'); next.focus();
  const pending = next.events.click();
  assert.equal(next.attributes['aria-disabled'], 'true');
  assert.equal(panel.attributes['aria-busy'], 'true');
  assert.deepEqual(panel.children.slice(0, -1), original);
  assert.equal(document.activeElement, next);
  assert.ok(status());
  await next.events.click(); assert.equal(requests.length, 2);
  requests.at(-1).reject(new Error('fictional page unavailable')); await pending;
  assert.equal(document.activeElement, next);
  assert.equal(status().textContent, 'fictional page unavailable');
  assert.deepEqual(panel.children.slice(0, -1), original);
  assert.equal(next.attributes['aria-disabled'], undefined);
  assert.equal(panel.attributes['aria-busy'], undefined);

  // Malformed history must not publish its partially rendered replacement.
  if (name === 'loadAttemptAnswers') {
    const malformed = next.events.click(); reply('broken page', null); await malformed;
    assert.equal(status().textContent, 'Fictional malformed history');
    assert.deepEqual(panel.children.slice(0, -1), original);
    assert.equal(document.activeElement, next);
  }
  const retry = next.events.click(); reply(22, 8); await retry;
  assert.equal(status(), undefined);
  assert.notEqual(pager('next'), next);
  assert.equal(document.activeElement, pager('next'));

  // Two different pagers may race: only the latest owns busy state and output.
  const first = pager('first'), second = pager('next'); first.focus();
  const older = first.events.click(), oldRequest = requests.at(-1);
  second.focus(); const newer = second.events.click();
  oldRequest.resolve(response(99, 4)); await older;
  assert.equal(panel.attributes['aria-busy'], 'true');
  assert.equal(second.attributes['aria-disabled'], 'true');
  assert.equal(first.attributes['aria-disabled'], undefined);
  assert.equal(document.activeElement, second);
  reply(33, null); await newer;
  assert.equal(document.activeElement, pager('first'));
  assert.equal(panel.attributes['aria-busy'], undefined);

  // Moving outside the refreshed panel must not move focus back into it.
  const back = pager('first'); back.focus();
  const outside = back.events.click(); initial.focus(); reply(44, 4); await outside;
  assert.equal(document.activeElement, initial);
  const finalNext = pager('next'); finalNext.focus();
  const final = finalNext.events.click(); reply(55, null); await final;
  assert.equal(document.activeElement, pager('first'));
  const noMore = pager('first'); noMore.focus();
  const empty = noMore.events.click(); reply(66, null); await empty;
  assert.equal(document.activeElement, initial);
  assert.equal(panel.attributes['aria-busy'], undefined);
  assert.deepEqual(requests.map(request => request.body.after), name === 'loadAttemptAnswers' ? [0, 4, 4, 4, 0, 8, 0, 4, 0] : [0, 4, 4, 0, 8, 0, 4, 0]);
}

test('nested answer paging keeps visible evidence, retries, focus and latest busy ownership', async () => {
  await assertNestedPaging('loadAttemptAnswers', '/api/attempts/answers', (label, next_after) => ({label, next_after}));
});

test('nested screenshot paging keeps visible evidence, retries, focus and latest busy ownership', async () => {
  await assertNestedPaging('loadAttemptScreenshots', '/api/attempts/screenshots', (missing_references, next_after) => ({
    items: [], contexts: {}, context_status: 'available', missing_references, next_after,
  }));
});
