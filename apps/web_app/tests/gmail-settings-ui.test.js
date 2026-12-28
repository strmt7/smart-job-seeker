const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const html = fs.readFileSync('apps/web_app/web/index.html', 'utf8');
const status = source.match(/let gmailStatusVersion = 0;[\s\S]*?async function gmailStatus\(\)[\s\S]*?\n}/)[0];

test('Gmail actions require a verified connection and ignore stale status responses', async () => {
  const group = html.match(/<fieldset id="gmail-actions" hidden disabled>([\s\S]*?)<\/fieldset>/)[1];
  for (const id of ['gmail-inbox-check', 'gmail-self-test', 'gmail-disconnect']) {
    assert.ok(group.includes(`id="${id}"`));
  }
  const actions = { hidden: true, disabled: true };
  const info = {};
  const requests = [];
  const read = vm.runInNewContext(status + '\ngmailStatus', {
    document: { querySelector: key => ({ '#gmail-actions': actions, '#gmail-info': info })[key] },
    api: path => {
      assert.equal(path, '/api/gmail/status');
      return new Promise(resolve => requests.push(connected => resolve({ connected, secure_storage: true })));
    },
  });
  const old = read();
  const newer = read();
  requests[1](false);
  await newer;
  requests[0](true);
  await old;
  assert.ok(actions.hidden && actions.disabled);
  assert.match(info.textContent, /No Gmail account/);
  const connected = read();
  requests[2](true);
  await connected;
  assert.ok(!actions.hidden && !actions.disabled);
  const malformed = read();
  assert.ok(actions.disabled);
  requests[3]('false');
  await assert.rejects(malformed, /incomplete/);
  assert.ok(actions.hidden && actions.disabled);
  assert.match(info.textContent, /Refresh/);
});
