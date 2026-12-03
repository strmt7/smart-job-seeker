const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const lines = source.split('\n');
const start = lines.findIndex(line => line.startsWith('async function offerListingRecovery('));
assert.ok(start >= 0);
const clearStart = source.indexOf('function clearListingInspectionReference(');
const clearEnd = source.indexOf('\n}', clearStart) + 2;
assert.ok(clearStart >= 0 && clearEnd > clearStart);
const panel = {children: [], replaceChildren(...nodes) { this.children = nodes; }, append(...nodes) { this.children.push(...nodes); }};
const pending = new Map([['waypoint-listing-inspection', 'newer']]);
const context = {
  document: {querySelector: () => panel},
  api: async () => ({}),
  element: (tag, text) => ({tag, text, actions: {}, addEventListener(name, action) { this.actions[name] = action; }}),
  candidateBatch: null,
  sessionStorage: {getItem: key => pending.get(key), removeItem: key => pending.delete(key)},
  notify() {},
};
const recover = vm.runInNewContext(`${source.slice(clearStart, clearEnd)}\n(${lines.slice(start, start + 2).join('\n')})`, context);
(async () => {
  await recover('Possible closure wording: Closed Positions. Verify the current status.');
  assert.equal(panel.children.length, 1);
  assert.match(panel.children[0].text, /Closed Positions/);
  await recover();
  assert.equal(panel.children.length, 0);
  const discards = [];
  context.api = async (path, body) => {
    if (path === '/api/listing-inspect/pending') return {task_id: 'older'};
    assert.equal(path, '/api/listing-inspect/discard');
    discards.push(body.task_id);
    return {};
  };
  await recover();
  await panel.children.find(item => item.text === 'Discard finished inspection').actions.click();
  assert.deepEqual(discards, ['older']);
  assert.equal(pending.get('waypoint-listing-inspection'), 'newer');
  console.log('Listing recovery preserves review messages.');
})().catch(error => { console.error(error); process.exitCode = 1; });
