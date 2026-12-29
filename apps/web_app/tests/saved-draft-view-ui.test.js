const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('async function showStoredDrafts(');
const end = source.indexOf('async function followDraft(', start);
assert.ok(start >= 0 && end > start);

function element(tag, text) {
  return {
    tag, text, children: [], parent: null,
    setAttribute(name, value) { this[name] = value; },
    focus() { focused = this; },
    get isConnected() { return this === panel || this.parent?.isConnected === true; },
    append(...children) { for (const child of children) { this.children.push(child); child.parent = this; } },
    replaceChildren(...children) { for (const child of this.children) child.parent = null; this.children = []; this.append(...children); },
    addEventListener(_type, click) { this.click = click; },
  };
}
let focused;
const panel = element('section');
const requests = [];
const shown = [];
const ctx = vm.createContext({
  setWorkspaceView() {}, document: { querySelector: () => panel }, element,
  api: (route, body) => new Promise(resolve => requests.push({ route, body, resolve })),
  showLetter: (job, draft) => shown.push([job.id, draft]),
  showHistoricalDraft: (_output, draft) => shown.push(['historical', draft]),
  notify: () => assert.fail('Unexpected error notice'),
});
vm.runInContext(source.slice(start, end), ctx);
const job = { id: 'fixture-role', title: 'Engineer', employer: 'Fixture' };
const entries = { drafts: ['draft-a', 'draft-b'].map(id => ({ id, kind: 'cv', created_at: 1700000000 })) };

(async () => {
  const staleList = ctx.showStoredDrafts(job);
  const otherWork = element('p', 'Application work in progress');
  panel.replaceChildren(otherWork);
  requests[0].resolve(entries);
  await staleList;
  assert.deepEqual(panel.children, [otherWork]);

  const list = ctx.showStoredDrafts(job);
  requests[1].resolve(entries);
  await list;
  const buttons = panel.children[1].children.filter(node => node.tag === 'button');
  const first = buttons[0].click();
  const second = buttons[1].click();
  assert.deepEqual(requests.slice(2).map(request => request.body.draft_id), ['draft-a', 'draft-b']);
  requests[3].resolve({ current: true, job, result: { draft: 'newer selection' } });
  await second;
  requests[2].resolve({ current: false, result: { draft: 'older selection' } });
  await first;
  assert.deepEqual(shown, [['fixture-role', 'newer selection']]);

  const detached = buttons[1].click();
  panel.replaceChildren(otherWork);
  requests[4].resolve({ current: true, job, result: { draft: 'detached response' } });
  await detached;
  assert.deepEqual(shown, [['fixture-role', 'newer selection']]);
  assert.deepEqual(panel.children, [otherWork]);
  const firstPage = ctx.showStoredDrafts(job);
  requests[5].resolve({ ...entries, next_start: 'draft-c' });
  await firstPage;
  const output = panel.children[1];
  const nav = () => output.children.find(n => n.tag === 'nav');
  const navigate = label => nav().children.find(n => n.text === label).click();
  const older = navigate('Older drafts');
  assert.equal(requests[6].body.start, 'draft-c');
  requests[6].resolve({ drafts: [{ id: 'draft-c', kind: 'cv', created_at: 4 }], next_start: null });
  await older;
  assert.equal(focused.text, 'Page 2');
  const newer = navigate('Newer drafts');
  assert.equal(requests[7].body.start, 'draft-a');
  requests[7].resolve({ ...entries, next_start: 'draft-c' });
  await newer;
  assert.equal(focused.text, 'Page 1');
  const olderAgain = navigate('Older drafts');
  const samePageSelection = output.children.find(n => n.tag === 'button').click();
  requests[9].resolve({ current: false, result: { draft: 'chosen during page request' } });
  await samePageSelection;
  requests[8].resolve({ drafts: [], next_start: null });
  await olderAgain;
  assert.deepEqual(shown.at(-1), ['historical', 'chosen during page request']);
  assert.ok(output.children.some(n => n.text === 'Back to saved drafts'));
  const selection = {id:'exact', kind:'cv', batch_id:'batch'};
  const direct = ctx.showStoredDrafts(job, selection);
  assert.equal(requests[10].route, '/api/draft/read');
  assert.deepEqual({...requests[10].body}, {id:job.id, draft_id:'exact', batch_id:'batch'});
  requests[10].resolve({current:false, result:{job_id:job.id, kind:'cv', draft:'previous version'}});
  await direct;
  assert.deepEqual(shown.at(-1), ['historical', 'previous version']);
  const errors = [];
  ctx.notify = message => errors.push(message);
  const mismatch = ctx.showStoredDrafts(job, selection);
  requests[11].resolve({current:true, job, result:{job_id:job.id, kind:'cover_letter', draft:'wrong document'}});
  await mismatch;
  assert.equal(errors.length, 1);
  assert.deepEqual(shown.at(-1), ['historical', 'previous version']);
  console.log('Saved drafts ignore responses for replaced panels and older selections.');
})().catch(error => { console.error(error); process.exitCode = 1; });
