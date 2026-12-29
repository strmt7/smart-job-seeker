'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const menu = source.match(/^function jobOptions\([^]*?^}/m)?.[0];
assert.ok(menu);

function node(tag, text = '') {
  return {
    tag, text, children: [], listeners: {}, dataset: {}, checked: false,
    append(...items) { this.children.push(...items); },
    addEventListener(event, handler) { this.listeners[event] = handler; },
  };
}

function render({ pending = null, source = 'user_supplied_url', shared = false } = {}) {
  const calls = [];
  const context = {
    pendingApplicationCheck: () => pending, applicationChecks: new Map(),
    duplicateBatch: null, unclaimedApplicationCheck: null, savedListingReinspection: () => node('button'),
    sourceApplicationLink: () => null, element: node, window: {},
    document: { createElement: node, documentElement: { dataset: {} } },
    runStandaloneApplicationCheck: async (job, choices) => { calls.push({ job, choices }); },
  };
  const make = vm.runInNewContext(`(${menu})`, context);
  const job = { id:'fixture', canonical_url:'https://example.test/job', source };
  const details = node('div');
  const { more } = make({ job, source_application_shared: shared }, details);
  return { calls, more, form:details.children.find(item => item.dataset.section === 'formtools') };
}

(async () => {
  for (const enabled of [false, true]) {
    const { form, calls } = render();
    const [label, , button] = form.children[1].children;
    const box = label.children[0];
    assert.equal(box.checked, false);
    box.checked = enabled;
    await button.listeners.click();
    assert.equal(calls.length, 1);
    assert.equal(calls[0].choices.allowExternal, enabled);
  }
  assert.equal(render({ source:'jobicy' }).form, undefined);
  assert.equal(render({ shared:true }).form.open, true);
  assert.equal(render({ pending:{ job:'elsewhere' } }).form.children[1].children.at(-1).disabled, true);
  const { more, form } = render({ pending:{ job:'fixture' } });
  assert.equal(more.open && form.open, true);
  assert.deepEqual(form.children[1].children.map(item => item.text), ['Resume application check']);
  console.log('External application check and recovery controls passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
