const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function showBoardSalary(');
const end = source.indexOf('\nfunction showGreenhousePay(', start);
assert.ok(start >= 0 && end > start);
const show = vm.runInNewContext(`(${source.slice(start, end)})`, {element: (tag, text) => text});
const lines = [];
const panel = {append: (...values) => lines.push(...values)};
assert.equal(show(panel, null), false);
assert.equal(show(panel, {source: 'lever', range: {}}), false);
assert.equal(show(panel, {source: 'unknown', range: {minimum: '12'}}), false);
assert.deepEqual(lines, []);
assert.equal(show(panel, {source: 'jobicy', observed_at: 1700000000, range: {minimum: '9007199254740993.125', currency: 'KWD', period: 'hourly'}}), true);
assert.match(lines[0], /Jobicy.*minimum 9007199254740993\.125 · KWD · hourly/);
assert.match(lines[1], /2023-11-14 UTC.*gross or net/);
lines.length = 0;
show(panel, {source: 'lever', range: {maximum: '4000000', terms: 'Tokyo only'}});
assert.match(lines[0], /Lever.*maximum 4000000 · currency unspecified · pay period unspecified/);
assert.equal(lines[1], 'Tokyo only');
assert.doesNotMatch(lines[2], /Observed/);
const capturedStart = source.indexOf('function showCapturedSalary(');
assert.ok(capturedStart >= 0 && capturedStart < start);
const tierStart = source.indexOf('function showTieredCompensation(');
assert.ok(tierStart > capturedStart && tierStart < start);
const captured = vm.runInNewContext(`(${source.slice(capturedStart, tierStart)})`, {element: (tag, text) => text});
lines.length = 0;
captured(panel, {salary_evidence: {currency: 'CAD', value: {minValue: 24, maxValue: 32, unitText: 'HOUR'}}, matches_current_url: false});
assert.match(lines[0], /different URL/);
assert.match(lines[1], /Original listing salary: 24–32 · CAD · HOUR/);
assert.match(lines[2], /Capture date unavailable/);
function node(tag, text = '') { return {tag, text, children: [], append(...items) {this.children.push(...items);}}; }
const tiered = vm.runInNewContext(`(${source.slice(tierStart, start)})`, {element: node});
const tierPanel = node('section');
assert.equal(tiered(tierPanel, {observed_at: 1700000000, compensation: {
  incomplete: true, tiers: [
    {title: 'North', summary: 'North only', notes: 'Experience applies', components: [
      {kind:'Salary', minimum:'9007199254740993.125', currency:'KWD', interval:'1 YEAR'},
      {kind:'EquityPercentage', minimum:'0.0', maximum:'1.75', interval:'NONE'}]},
    {title:'South', components:[{kind:'Bonus', summary:'Offers bonus'}]}],
  summary:'Publisher summary', salary_summary:null, summary_components:[],
}}), true);
const groups = tierPanel.children.filter(n => n.tag === 'details');
assert.deepEqual(groups.map(g => g.children[0].text), ['North','South','Publisher’s pay summary']);
const north = groups[0].children.find(n => n.tag === 'ul').children.map(li => li.text);
assert.match(north[0], /9007199254740993\.125 · KWD/);
assert.match(north[1], /0\.0–1\.75%/);
assert.doesNotMatch(north[1], /NONE/);
assert.match(groups[1].children[1].children[0].text, /Offers bonus/);
assert.ok(tierPanel.children.some(n => n.text.includes('could not be displayed')));
console.log('Public salary fields preserve publisher units, limits, date and geographic terms.');

async function greenhouseChecks() {
  function element(tag, text = '') {
    const attributes = new Map();
    return {
      ...node(tag), textContent: text,
      setAttribute: (name, value) => attributes.set(name, value),
      getAttribute: name => attributes.get(name),
      removeAttribute: name => attributes.delete(name),
      replaceChildren() { this.children.length = 0; },
      addEventListener(name, listener) { this[name] = listener; },
    };
  }
  const future = source.indexOf('\nfunction showListingDateEvidence(', end);
  const routes = [];
  const replies = [];
  let reloads = 0;
  const publicChecks = source.slice(source.indexOf('async function startPublicCheck('), source.indexOf('function pendingApplicationCheck('));
  const showGreenhouse = vm.runInNewContext(`${publicChecks}\n(${source.slice(end, future)})`, {
    element,
    setTimeout: resolve => resolve(),
    crypto: {getRandomValues: bytes => bytes.fill(12)},
    listingEvidenceRequest: job => ({id: job.id, expected_listing: {title: job.title}}),
    api: async (route, body) => {
      routes.push([route, body.id || body.task_id, body.request_id]);
      const response = replies.shift();
      if (response instanceof Error) throw response;
      return response;
    },
  });
  const job = {id: 'selected', title: 'Engineer'};
  const section = element('section');
  showGreenhouse(section, null, job, () => { reloads++; });
  const [results, button, status] = section.children;
  assert.equal(routes.length, 0);
  assert.equal(button.textContent, 'Check Greenhouse pay');
  const saved = {checked_at: 1700000000, pay: {ranges: [
    {title: 'On Target Earnings', currency: 'USD', minimum_cents: '900719925474099301',
      maximum_cents: '900719925474099309', disclosure: 'Includes variable commission.'},
    {title: 'Base pay', currency: 'EUR', maximum_cents: '55'},
  ], incomplete: false}};
  replies.push(new TypeError('Local admission reply interrupted'), {task_id:'task'},
    new TypeError('Local poll reply interrupted'), {status:'running'}, {status:'complete'}, {greenhouse_pay:saved});
  await Promise.all([button.click(), button.click()]);
  assert.deepEqual(routes, [
    ['/api/greenhouse-pay/check','selected','0c'.repeat(16)],
    ['/api/greenhouse-pay/check','selected','0c'.repeat(16)],
    ['/api/greenhouse-pay/poll','task',undefined], ['/api/greenhouse-pay/poll','task',undefined],
    ['/api/greenhouse-pay/poll','task',undefined], ['/api/listing-salary-evidence','selected',undefined],
  ]);
  assert.match(results.children[0].textContent, /2023-11-14 22:13 UTC/);
  assert.equal(results.children[1].textContent, 'On Target Earnings · 9007199254740993.01–9007199254740993.09 · USD');
  assert.equal(results.children[2].children[1].textContent, 'Includes variable commission.');
  assert.equal(results.children[3].textContent, 'Base pay · up to 0.55 · EUR');
  replies.push({task_id:'task2'}, {status:'failed',error:'Publisher offline'});
  await button.click();
  assert.equal(button.textContent, 'Recheck Greenhouse pay');
  assert.equal(status.textContent, 'Publisher offline');
  assert.match(results.children[1].textContent, /On Target Earnings/);
  replies.push({task_id:'task3'}, {status:'complete'}, {greenhouse_pay:{
    checked_at:1700000001, pay:{ranges:[],incomplete:false},
  }});
  await button.click();
  assert.match(results.children[1].textContent, /no published pay ranges/);
  replies.push({task_id:'task4'}, {status:'changed'});
  await button.click();
  assert.equal(reloads, 1);
  routes.length = 0;
  replies.push({task_id:'pending-task'}, ...Array.from({length: 60}, () => ({status:'running'})));
  await button.click();
  assert.equal(routes.length, 61);
  assert.ok(routes.slice(1).every(([route, id]) => route === '/api/greenhouse-pay/poll' && id === 'pending-task'));
  assert.match(status.textContent, /still being saved/);
  assert.match(results.children[1].textContent, /no published pay ranges/);
}
greenhouseChecks().catch(error => { console.error(error); process.exitCode = 1; });
