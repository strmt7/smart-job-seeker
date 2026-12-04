const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const line = source.split('\n').find(value => value.startsWith('function attachmentNameNotice('));
assert.ok(line, 'attachment filename notice must exist');
const notice = vm.runInNewContext(`(${line})`);
assert.equal(notice({name:'resume.pdf',attachment_name:'resume.pdf'}), 'Website filename: resume.pdf');
assert.equal(notice({name:'CON.pdf',attachment_name:'_CON.pdf'}), 'Website filename: _CON.pdf (adjusted for Windows; the saved document name is unchanged).');
assert.match(notice({name:'resume.pdf'}), /unavailable/);
function element(tag, textContent = '') {
  return {
    tag, textContent, children: [], events: {}, value: '', isConnected: true,
    append(...items) { this.children.push(...items); },
    prepend(...items) { this.children.unshift(...items); },
    replaceChildren(...items) { this.children = items; if (tag === 'select') this.value = ''; },
    addEventListener(name, fn) { this.events[name] = fn; },
    setAttribute() {},
    focus() { this.focused = true; },
  };
}

(async () => {
  const panel = element('fieldset'), calls = [], notices = [], reads = [];
  let attachReply;
  const ctx = {
    element, document: {createElement: element},
    Option: class { constructor(text, value) { Object.assign(this, {textContent: text, value}); } },
    attachmentNameNotice: notice, attachmentDraftEvidenceMessage: () => '',
    notify: text => notices.push(text),
    api: (route, body) => {
      calls.push({route, body});
      return new Promise((resolve, reject) => {
        if (route === '/api/form/attach') attachReply = resolve;
        else reads.push({resolve, reject});
      });
    },
    panel,
  };
  const helperStart = source.indexOf('function linkedPdfReviews(');
  const helperEnd = source.indexOf('function emailAttachment(', helperStart);
  const formStart = source.indexOf('function formAttachmentDocumentPicker(');
  const formEnd = source.indexOf('function replacementReviewKind(', formStart);
  vm.runInNewContext(`
    ${source.slice(helperStart, helperEnd)}
    ${source.slice(formStart, formEnd)}
    appendFormAttachment(panel, 'job-a', 'form-a', {label: 'Resume', selector: '#file'},
      new Map([['first', {id:'first', name:'CON.pdf', attachment_name:'_CON.pdf'}],
       ['second', {id:'second', name:'Letter.pdf', attachment_name:'Letter.pdf'}]]));
  `, ctx);
  const [row] = panel.children;
  const [, select, filename, , reviews, details, ackLabel, attach] = row.children;
  const [ack] = ackLabel.children;
  assert.equal(attach.disabled, true);
  assert.equal(select.children.length, 3);

  select.value = 'first';
  const first = select.events.change();
  assert.match(filename.textContent, /_CON.pdf/);
  select.value = 'second';
  const second = select.events.change();
  reads[1].reject(new Error('Read interrupted'));
  await second;
  assert.equal(reviews.disabled, true);
  const retry = details.children.find(item => item.textContent === 'Retry linked PDF reviews');
  retry.events.click();
  assert.equal(select.focused, true);
  const attempt = {attempt_id: 'chosen', started_at: 1700000000, status: 'complete',
    context_current: true, report: {complete: true, findings: []}};
  reads[2].resolve({reviews: [attempt]});
  await new Promise(resolve => setImmediate(resolve));
  reads[0].resolve({reviews: [{...attempt, attempt_id: 'obsolete'}]});
  await first;
  assert.deepEqual(reviews.children.map(item => item.value), ['', 'chosen']);

  reviews.value = 'chosen';
  reviews.events.change();
  await attach.events.click();
  assert.match(notices[0], /acknowledge/);
  ack.checked = true;
  const sent = attach.events.click();
  assert.equal(attach.disabled, true);
  assert.deepEqual(JSON.parse(JSON.stringify(calls.at(-1))), {
    route: '/api/form/attach', body: {session_id: 'form-a', selector: '#file', document_id: 'second',
      expected_attachment_name: 'Letter.pdf', reviewed: true, visual_review_attempt: 'chosen', reviewed_visual_findings: true},
  });
  select.value = '';
  await select.events.change();
  attachReply({name: 'Letter.pdf', attachment_name: 'Letter.pdf', manual_review: []});
  await sent;
  assert.equal(attach.disabled, true);
  assert.equal(ack.checked, false);
  assert.match(panel.children.at(-1).textContent, /Attached Letter.pdf to Resume/);
  const {select: picker, searchControls: [searchLabel, pages]} = vm.runInContext(`
    formAttachmentDocumentPicker('Another file', new Map(Array.from({length: 105}, (_, index) => {
      const id = 'id-' + index;
      return [id, {id, name: 'Fictional PDF ' + index + '.pdf'}];
    })))
  `, ctx);
  const [search] = searchLabel.children;
  const [previous, status, next] = pages.children;
  assert.equal(picker.children.length, 51);
  next.events.click();
  picker.value = 'id-62';
  next.events.click();
  assert.equal(status.textContent, 'Page 3 of 3');
  assert.equal(previous.focused, true);
  assert.equal(picker.value, 'id-62');
  search.value = ' pdf 103 ';
  search.events.input();
  assert.deepEqual(picker.children.map(item => item.value), ['', 'id-62', 'id-103']);
  assert.equal(picker.value, 'id-62');
  search.value = 'no match';
  search.events.input();
  assert.equal(status.textContent, 'No PDFs match this search.');
  assert.deepEqual(picker.children.map(item => item.value), ['', 'id-62']);
  console.log('Attachment filename, review ownership and retry checks passed.');
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
