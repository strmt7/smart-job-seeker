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
    get isConnected() { return this === panel || this.parent?.isConnected === true; },
    append(...children) { for (const child of children) { this.children.push(child); child.parent = this; } },
    replaceChildren(...children) { for (const child of this.children) child.parent = null; this.children = []; this.append(...children); },
    addEventListener(_type, click) { this.click = click; },
  };
}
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
  console.log('Saved drafts ignore responses for replaced panels and older selections.');
})().catch(error => { console.error(error); process.exitCode = 1; });
