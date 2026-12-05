const assert = require('node:assert/strict');
const fs = require('node:fs');
const { test } = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('async function followDocumentRead(');
const end = source.indexOf('\nlet pdfPreviewBusy', start);
assert.ok(start >= 0 && end > start);
const read = vm.runInNewContext(`(${source.slice(start, end)})`, { setTimeout: callback => callback(), performance:{now:()=>0} });

test('a successful status read resets the consecutive document retry count', async () => {
  const failure = Error('connection reset');
  const complete = { status: 'complete', text: 'Fictional CV' };
  const responses = [failure, failure, { status: 'running' }, failure, failure, complete];
  const received = await read(async () => {
    const response = responses.shift();
    if (response instanceof Error) throw response;
    return response;
  });
  assert.equal(received, complete);
  assert.deepEqual(responses, []);
});

test('a document read stops after two consecutive transport retries', async () => {
  let calls = 0;
  await assert.rejects(read(async () => {
    calls++;
    throw Error('network unavailable');
  }), /network unavailable/);
  assert.equal(calls, 3);
});

test('an HTTP refusal of a document status is reported immediately', async () => {
  let calls = 0;
  await assert.rejects(read(async () => {
    calls++;
    const error = Error('not found');
    error.httpStatus = 404;
    throw error;
  }), /not found/);
  assert.equal(calls, 1);
});

test('bounded document collection returns control after 240 reads or a detached view',async()=>{
 let calls=0;
 assert.equal(await read(async()=>{calls++;return {status:'running'};}),null);
 assert.equal(calls,240);
 calls=0;
 assert.equal(await read(async()=>{calls++;return {status:'running'};},{visible:()=>calls===0}),null);
 assert.equal(calls,1);
});
