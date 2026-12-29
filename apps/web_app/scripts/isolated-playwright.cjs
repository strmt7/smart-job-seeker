'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const {createInterface} = require('node:readline');

// Playwright's transport overload accepts CDP messages without a port or WebSocket.
async function isolatedBrowser({start, python, worker, result, file, chromium}) {
  const child = start(python, ['-I', '-B', worker]);
  const send = message => child.stdin.write(JSON.stringify(message) + '\n');
  const transport = {
    send({id, method, params, sessionId}) {
      result.lastCommand = {id, method, attached: Boolean(sessionId)};
      send({id, method, params: params ?? {}, ...(sessionId ? {sessionId} : {})});
    },
    close() {if (child.stdin.writable) child.stdin.end('{"op":"close"}\n');},
  };
  const lines = createInterface({input: child.stdout});
  const ready = new Promise((resolve, reject) => {
    lines.on('line', line => {
      const event = JSON.parse(line);
      if (event.type === 'ready') resolve(event);
      else if (event.type === 'closed') result.closed = event;
      else if (event.type) {
        result.errors.push(event.code || event.type);
        reject(Error('Unexpected isolation event'));
      } else transport.onmessage?.(event);
    });
    child.done.then(() => {
      transport.onclose?.();
      reject(Error('Isolated engine exited before readiness'));
    });
  });
  send(JSON.parse(fs.readFileSync(file('browser.private.json'))));
  result.ready = await ready;
  assert.equal(result.ready.appcontainer, true);
  assert.equal(result.ready.capabilities, 0);
  assert.equal(result.ready.network_isolation.loopback_exempt, false);
  return chromium.connectOverCDP(transport, {timeout: 15000});
}

const readRoutes = new Set([
  'GET /', 'GET /api/state', 'GET /api/tool-status', 'GET /api/native-model-preferences',
  'GET /api/model-status', 'GET /api/runtime-start/active', 'GET /api/model-install/active',
  ...['jobs/review-list', 'preparation/status', 'letter/export-pending', 'search-plan/pending', 'discover/pending', 'gmail/status',
    'storage/status', 'documents/convert-pdf-pending', 'web-search/selection', 'web-search/pending',
    'web-search/batch-pending', 'application-check/pending', 'listing-inspect/pending',
    'documents/edit-template-pending', 'draft/pending', 'form/recapture-pending',
    'tools-setup/pending', 'pdf-setup/pending', 'pdf-probe/pending'].map(name => 'POST /api/' + name),
]);

module.exports = {isolatedBrowser, readRoutes};
