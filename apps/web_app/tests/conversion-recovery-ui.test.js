const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('async function startDocumentConversion(');
const end = source.indexOf("document.querySelector('#resume-conversion').addEventListener", start);
assert.ok(start >= 0 && end > start);
const helpers = source.slice(start, end);

(async () => {
  let stored = 'older-task', followed = [], calls = 0, response = {active:true,task_id:'new-task'};
  const sessionStorage = {getItem:()=>stored,setItem:(_,value)=>{stored=value;}};
  const context = {conversionAdmission:false,conversionFollowing:false,sessionStorage,api:async(path)=>{calls++;assert.equal(path,'/api/documents/convert-pdf-pending');return response;},updateConversionControl:()=>{},followConversion:async id=>followed.push(id)};
  vm.runInNewContext(helpers, context);
  const recover = context.recoverPendingConversion;
  await recover();
  assert.equal(stored, 'new-task');
  assert.deepEqual(followed, ['new-task']);
  response = {active:false};
  followed = [];
  await recover();
  assert.deepEqual(followed, ['new-task']);
  stored = null;
  followed = [];
  await recover();
  assert.deepEqual(followed, []);
  context.conversionFollowing = true;
  await recover();
  assert.equal(calls, 3);
  assert.ok(source.includes('void recoverPendingConversion().catch(conversionError)'));

  const task = 'a'.repeat(32);
  const doc = {id: 'selected-source', name: 'Fictional notes.txt'};
  const button = {disabled: false};
  const requestLog = [], notices = [], failures = [];
  let rejectStart;
  context.conversionFollowing = false;
  context.notify = message => notices.push(message);
  context.conversionError = error => failures.push(error.message);
  context.api = (path, body) => {
    requestLog.push(path);
    if (path === '/api/documents/convert-pdf-start') {
      assert.equal(body.id, doc.id);
      return new Promise((_, reject) => { rejectStart = reject; });
    }
    return Promise.resolve(response);
  };
  response = {active: true, task_id: task, source_document_id: doc.id};
  const admit = context.startDocumentConversion(doc, button);
  assert.equal(button.disabled, true);
  await context.startDocumentConversion({id: 'same-name-other-source', name: doc.name}, {disabled: false});
  await recover();
  assert.deepEqual(requestLog, ['/api/documents/convert-pdf-start']);
  assert.match(notices.at(-1), /Checking the current PDF conversion/);
  rejectStart(Error('Network interrupted'));
  await admit;
  assert.deepEqual(requestLog, ['/api/documents/convert-pdf-start', '/api/documents/convert-pdf-pending']);
  assert.deepEqual(followed, [task]);
  assert.equal(stored, task);
  assert.equal(button.disabled, false);

  stored = null;
  response = {...response, source_document_id: 'same-name-other-source'};
  const mismatch = context.startDocumentConversion(doc, button);
  rejectStart(Error('Lost start for a different document'));
  await mismatch;
  assert.equal(stored, null);
  assert.deepEqual(followed, [task]);
  assert.equal(failures.at(-1), 'Lost start for a different document');

  requestLog.length = 0;
  const refused = context.startDocumentConversion(doc, button);
  rejectStart(Object.assign(Error('Unsupported format'), {httpStatus: 400}));
  await refused;
  assert.deepEqual(requestLog, ['/api/documents/convert-pdf-start']);
  assert.equal(failures.at(-1), 'Unsupported format');
  assert.equal(context.conversionAdmission, false);

  let finishRecovery;
  context.api = path => {
    assert.equal(path, '/api/documents/convert-pdf-pending');
    return new Promise(resolve => { finishRecovery = resolve; });
  };
  const recovering = recover();
  await context.startDocumentConversion(doc, button);
  finishRecovery({active: false});
  await recovering;
  assert.equal(context.conversionAdmission, false);
  console.log('Conversion recovery UI checks passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
