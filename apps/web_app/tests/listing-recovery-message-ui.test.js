const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const clearStart = source.indexOf('function clearListingInspectionReference(');
const implementationEnd = source.indexOf('\nasync function recoverSavedListingInspection(', clearStart);
const helpers=source.slice(source.indexOf("const listingInspectionKey="),source.indexOf('async function runCandidateBatch('));
assert.ok(clearStart >= 0 && implementationEnd > clearStart);
const pendingKey = 'waypoint-listing-inspection';

function fixture(active, saved = null) {
  const node = (tag, text) => ({
    tag, text, children: [], actions: {}, isConnected: true,
    replaceChildren(...nodes) { this.children = nodes; },
    append(...nodes) { this.children.push(...nodes); },
    addEventListener(name, action) { this.actions[name] = action; },
  });
  const panel = node('div');
  const storage = new Map(saved ? [[pendingKey, saved]] : []);
  const requests = [], collected = [], opened = [];
  const context = {
    document: {querySelector: () => panel},
    async api(path, body) {
      requests.push([path, body.task_id]);
      if (path === '/api/listing-inspect/pending') return {task_id: active};
      assert.equal(path, '/api/listing-inspect/discard');
      return {discarded: true};
    },
    element: node,
    candidateBatch: null,
    sessionStorage: {
      getItem: key => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, value),
      removeItem: key => storage.delete(key),
    },
    async openConfirmedSavedJob(id, current) { if (current()) opened.push(id); },
    notify() {},
  };
  const {offerListingRecovery, clearListingInspectionReference} = vm.runInNewContext(
    `${helpers}\n${source.slice(clearStart, implementationEnd)}\n({offerListingRecovery, clearListingInspectionReference})`, context);
  context.followListingInspection = async receipt => {
    collected.push(receipt.task);
    clearListingInspectionReference(receipt);
    return {status: 'complete', saved: {id: 'exact-role'}};
  };
  function find(text, root = panel) {
    if (root.text === text) return root;
    for (const child of root.children) {
      const match = find(text, child);
      if (match) return match;
    }
  }
  return {offerListingRecovery, panel, storage, requests, collected, opened, find};
}

test('closed-listing review messages stay visible without a recovery task', async () => {
  const trial = fixture(null);
  const message = 'Possible closure wording: Closed Positions. Verify the current status.';
  await trial.offerListingRecovery(message);
  assert.ok(trial.find(message));
  await trial.offerListingRecovery();
  assert.equal(trial.panel.children.length, 0);
});

test('discarding the live task keeps a different retained receipt available', async () => {
  const trial = fixture('older', 'newer');
  await trial.offerListingRecovery();
  await trial.find('Discard finished inspection').actions.click();
  assert.deepEqual(trial.requests.filter(([path]) => path.endsWith('/discard')), [['/api/listing-inspect/discard', 'older']]);
  assert.equal(trial.storage.get(pendingKey), 'newer');
  assert.ok(trial.find('Recover previous inspection result'));
});

test('a lost final reply can be recovered in place after the active inspection has closed', async () => {
  const trial = fixture(null, 'retained');
  await trial.offerListingRecovery('Connection interrupted');
  const recover = trial.find('Recover previous inspection result');
  assert.ok(recover);
  assert.equal(trial.find('Discard finished inspection'), undefined);
  await recover.actions.click();
  assert.deepEqual(trial.collected, ['retained']);
  assert.equal(trial.storage.has(pendingKey), false);
  await trial.find('Open saved job').actions.click();
  assert.deepEqual(trial.opened, ['exact-role']);
  assert.deepEqual(trial.requests, [['/api/listing-inspect/pending', undefined]]);
});
