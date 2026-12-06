const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/scripts/qualify-source-copy.cjs', 'utf8');
const start = source.indexOf('function sourceCopyReadyAddress(');
const end = source.indexOf('async function expand(', start);
assert.ok(start >= 0 && end > start);
const ready = vm.runInNewContext(`${source.slice(start,end)}\nsourceCopyReadyAddress`);
const token = 'a'.repeat(64);
const address = `http://127.0.0.1:12345/#${token}`;
const opening = `Smart Jobseeker opening: ${address}\n`;
assert.equal(ready(opening), null);
assert.equal(ready(`${opening}log: ${address}\n`), null);
assert.equal(ready(`${opening}Smart Jobseeker: ${address.slice(0,-1)}`), null);
assert.equal(ready(`${opening}Smart Jobseeker: ${address}`), null);
for (const ending of ['\n','\r\n']) {
  assert.deepEqual(JSON.parse(JSON.stringify(ready(`${opening}Smart Jobseeker: ${address}${ending}`))), {address,token});
}
console.log('Saved-source qualification waits for the complete workspace-ready announcement.');
