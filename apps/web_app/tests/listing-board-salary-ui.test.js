const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function showBoardSalary(');
const end = source.indexOf('\nfunction showListingDateEvidence(', start);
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
