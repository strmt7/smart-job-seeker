// The historical view is read-only and shares the selected description request.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const start = source.indexOf('function readSavedDescription(');
const end = source.indexOf('function renderSelectedJob(',start);
assert.ok(start > 0 && end > start);
const node = (tag, textContent = '', className = '') => ({
  tag, textContent, className, children:[], isConnected:true,
  append(...nodes) { this.children.push(...nodes); },
  replaceChildren(...nodes) { this.children = nodes; },
  addEventListener(event,fn) { this[event] = fn; },
});
const pending = [];
const app = {
  element:node, listingDescriptions:new WeakMap(),
  api: (route,body) => {
    assert.equal(route,'/api/listing-description');
    return new Promise(resolve => pending.push({resolve, id:body.id}));
  },
};
vm.runInNewContext(source.slice(start,end),app);

const observed = {checked_at:1700000000,source_route:false,matches_saved:true,
  finding:{kind:'inspected',fields:2,upload:true,obstructed:false,redirected:false,
    sign_in:false,verification:false,followed:false}};
const outcome = finding => app.linkCheckSummary({...observed, finding});
const summary = finding => [outcome(finding).title,outcome(finding).detail].join(' ');
assert.equal(outcome(observed.finding).review,false);
assert.equal(outcome({...observed.finding,email_upload:'same_form'}).review,false);
for (const item of [{fields:0,upload:false},{sign_in:true},{obstructed:true},{redirected:true},{email_upload:'separate_forms'},{email_upload:'unknown'}])
  assert.equal(outcome({...observed.finding,...item}).review,true);
assert.match(outcome({...observed.finding,verification:true,email_upload:'separate_forms'}).title,/Verification/);
assert.match(summary({...observed.finding,fields:0}),/finish the check/);
for (const finding of [{kind:'http',status:200,followed:false},{kind:'empty'},null,{kind:'inspected',fields:-1}])
  assert.match(summary(finding),/finish the check/);
assert.match(summary({kind:'http',status:410,followed:true}),/Application page unavailable.*410/);
assert.match(summary({kind:'http',status:403,followed:false}),/^Page unavailable/);
assert.match(summary({kind:'redirected'}),/another site/);
assert.match(summary({kind:'changed_posting'}),/different page/);
assert.match(summary({...observed.finding,verification:true,sign_in:true}),/Verification.*Sign-in/);
assert.match(summary({...observed.finding,obstructed:true,fields:0,upload:false}),/needs review.*No fields/);
assert.match(summary({...observed.finding,email_upload:'same_form'}),/One form includes both/);
assert.match(summary({...observed.finding,email_upload:'separate_forms'}),/separate forms/);
assert.match(summary({...observed.finding,email_upload:'unknown'}),/Couldn’t tell/);
for (const extra of [{email_upload:'same_form',upload:false},{email_upload:'same_form',fields:1},{email_upload:'accepted'}])
  assert.match(summary({...observed.finding,...extra}),/finish the check/);
assert.match(summary(observed.finding),/2 fields found.*file upload/);
assert.doesNotMatch(app.linkCheckSummary({...observed,matches_saved:false}).detail,/upload/);
const panel = node('section');
for (const bad of [null, [], [observed,observed], [null], [{source_route:'true'}]]) {
  app.showLinkChecks(panel,bad);
  assert.ok(panel.hidden && !panel.children.length);
}

(async () => {
  const first = {job:{id:'first'}}, second = {job:{id:'second'}};
  const text = node('div'), old = node('section'), oldText = node('div');
  const late = app.showSavedDescription(first,oldText,old);
  oldText.isConnected = false;
  const reading = app.showSavedDescription(second,text,panel);
  const shared = app.readSavedDescription(second);
  assert.deepEqual(pending.map(r => r.id),['first','second']);
  const reply = (job_id,link_checks) => ({job_id,description:'Description',truncated:false,link_checks});
  pending[1].resolve(reply('second',[observed,{...observed, source_route:true, matches_saved:false}]));
  await Promise.all([reading,shared]);
  assert.equal(panel.hidden,false);
  const [listing,application] = panel.children[1].children;
  assert.equal(listing.children[0].textContent,'Job listing');
  assert.equal(listing.children[1].dateTime,'2023-11-14T22:13:20.000Z');
  assert.match(listing.children[1].children[1].textContent,/ UTC$/);
  assert.equal(application.children[0].textContent,'Application page');
  assert.equal(application.children[2].textContent,'Check again');
  assert.match(application.children[3].textContent,/changed/);
  assert.equal(application.className,'check-review');
  assert.equal(listing.className,'');
  assert.equal(listing.children[1].children[3].textContent,
    new Date(observed.checked_at*1000).toLocaleString(undefined,
      {day:'numeric',month:'short',year:'numeric',hour:'2-digit',minute:'2-digit',hourCycle:'h23',timeZone:'UTC'})+' UTC');
  pending[0].resolve(reply('first',[observed]));
  await late;
  assert.equal(old.children.length,0);
  const mismatch = app.showSavedDescription({job:{id:'third'}},text,old);
  pending[2].resolve(reply('first',[observed]));
  await mismatch;
  assert.equal(old.children.length,0);
  assert.equal(text.children[1].textContent,'Try again');
  console.log('Saved link observations stay with the selected job and expose no application action.');
})().catch(error => {console.error(error); process.exitCode = 1;});
