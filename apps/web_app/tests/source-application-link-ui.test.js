const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const script = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const source = script.slice(script.indexOf('function sourceApplicationLink('), script.indexOf('function applicationCheckMessage('));
const visibility = script.slice(script.indexOf('function jobNeedsAvailabilityReview('), script.indexOf('function reconcileJobSelection('));
const startReview = script.match(/^async function startFormReview\([^]*?^}/m)?.[0];
assert.ok(startReview);
const calls = [];
const node = (tag, text) => ({tag, text, children: [], listeners: {}, append(...items) { this.children.push(...items); }, addEventListener(event, handler) { this.listeners[event] = handler; }});
const context = {URL, element: node, pendingApplicationCheck: () => null, api: async (path, body) => { calls.push({path, body}); return {task_id: 'task'}; }, sessionStorage: {setItem() {}}, runStandaloneApplicationCheck: async (job,choices) => { calls.push({path:'/api/application-check/start',body:{id:job,source_application:choices.sourceRoute}}); }, renderJobs() {}, followFormInspection: async () => {}, notify() {}, manualBrowser: {checked: false}};
vm.runInNewContext(`${startReview}\n${visibility}${source}`, context);
vm.runInNewContext(script.slice(script.indexOf('function applicationCheckMessage('), script.indexOf('function routeContactActions(')), context);
const identity = {id: 'fictional', canonical_url: 'https://jobs.example/role', title: 'Engineer', requisition_id: '200', content_hash: 'old'};
const job = {...identity, state: 'shortlisted'};
const link = context.sourceApplicationLink({source_application_url: 'https://jobs.example/role/application'}, job);
assert.equal(link.children[0].href, 'https://jobs.example/role/application');
assert.match(link.children[3].text, /Check that the page still opens/);
const shared = context.sourceApplicationLink({source_application_url: link.children[0].href, source_application_shared:true}, job);
assert.equal(shared.children[0].href,link.children[0].href);
assert.match(shared.children[3].text,/Several saved jobs.*individual listing/);
assert.equal(calls.length, 0);
for (const state of [{archived: true}, {jobicy_status: {status: 'closed'}}, {jobicy_status: {status: 'unknown'}}]) {
  const archived = context.sourceApplicationLink({source_application_url: link.children[0].href, ...state}, job);
  assert.deepEqual(archived.children.map(child => child.text), [
    'Open application page', 'Check application link',
    'The job board provided this link. Check that the page still opens.',
  ]);
}
for (const url of ['https://other.example/apply', 'https://jobs.example/apply?token=secret', 'javascript:alert(1)', 'https://person@jobs.example/apply']) {
  assert.equal(context.sourceApplicationLink({source_application_url: url}, job), null);
}
const check = {current: true, sourceRoute: true, listing: identity, revision: 'a'.repeat(64), listingUrl: job.canonical_url, url: 'https://jobs.example/role/application', text: 'Fictional result'};
assert.equal(context.applicationCheckMessage(check, job, {source_application_url: check.url}), 'Fictional result');
assert.match(context.applicationCheckMessage(check, job, {source_application_url: 'https://jobs.example/role/new'}), /out of date/);
assert.match(context.applicationCheckMessage(check, {canonical_url: 'https://jobs.example/other'}, {source_application_url: check.url}), /out of date/);
const changed = {...job, title: 'Technician', requisition_id: '201', content_hash: 'new'};
assert.match(context.applicationCheckMessage(check, changed, {source_application_url: check.url}), /out of date.*Earlier check.*Fictional result/);
assert.equal(context.applicationCheckMessage(check, {...job,state:'prepared',last_seen:'100'}, {source_application_url: check.url}), 'Fictional result');
const selectedStart = script.indexOf('if (applicationChecks.has(job.id)) {');
const selectedEnd = script.indexOf('if (constraintReviewLabel(row))', selectedStart);
assert.ok(selectedStart >= 0 && selectedEnd > selectedStart);
for (const [route, expected] of [[check.url, 'Fictional result'], ['https://jobs.example/role/new', 'out of date']]) {
  const panel = {children: [], append(item) { this.children.push(item); }};
  const ctx = {applicationChecks: new Map([[job.id, check]]), job, row: {source_application_url: route}, panel, element: node, routeContactActions: () => null, applicationCheckMessage: context.applicationCheckMessage};
  vm.runInNewContext(script.slice(selectedStart, selectedEnd), ctx);
  assert.match(panel.children[0].text, new RegExp(expected));
}
Promise.all([link.children[1].listeners.click(), link.children[2].listeners.click()]).then(() => {
  assert.equal(calls[0].path, '/api/application-check/start');
  assert.equal(calls[0].body.source_application, true);
  assert.equal(calls[1].path, '/api/form/inspect-start');
  assert.equal(calls[1].body.source_application, true);
  assert.equal(calls[1].body.require_no_session, true);
}).catch(error => { console.error(error); process.exitCode = 1; });
