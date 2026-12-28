const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const line = source.split('\n').find(value => value.startsWith('function showSavedSearchContext('));
assert.ok(line);
const element=(_tag,text,cls)=>({text,cls});
const show=vm.runInNewContext(`(${line})`,{element});
const panel={items:[],append(item){this.items.push(item)}};
show(panel,{search_context_matches_url:true,search_context:{engines:['one','two'],published_date:'2026-10-01',alternative_published_dates:['2026-10-02'],engines_limited:true,dates_limited:false}});
assert.match(panel.items[0].text,/one, two.*2026-10-01.*2026-10-02.*unverified/);
assert.match(panel.items[1].text,/bounded/);
const indexed={items:[],append(item){this.items.push(item)}};
show(indexed,{search_context_matches_url:true,search_context:{engines:[],published_date:'',indexed_date:'2026-10-03',alternative_indexed_dates:['2026-10-04'],alternative_published_dates:[],engines_limited:false,dates_limited:false}});
assert.match(indexed.items[1].text,/index captures: 2026-10-03, 2026-10-04.*do not confirm/);
const limited={items:[],append(item){this.items.push(item)}};
show(limited,{search_context_matches_url:true,search_context:{engines:[],published_date:'',alternative_published_dates:[],engines_limited:false,dates_limited:false,coverage_limited:true}});
assert.match(limited.items[1].text,/additional reports may be missing/);
const sponsored={items:[],append(item){this.items.push(item)}};
show(sponsored,{search_context_matches_url:true,search_context:{engines:[],published_date:'',alternative_published_dates:[],engines_limited:false,dates_limited:false,provider_sponsored_marker:true}});
assert.ok(sponsored.items.some(item=>/advertising or job sponsorship/.test(item.text)));
const missing={items:[],append(item){this.items.push(item)}};
show(missing,{search_context_status:'omitted_size_limit'});
assert.match(missing.items[0].text,/could not be retained/);
const start = source.indexOf('function matchDetails(');
const end = source.indexOf('\nlet duplicateCoverageTimer', start);
assert.ok(start >= 0 && end > start);
function node(_tag, text, cls) {
  return {text, cls, dataset: {}, items: [], events: {},
    append(...items) { this.items.push(...items); },
    replaceChildren(...items) { this.items = items; },
    addEventListener(type, action) { (this.events[type] ??= []).push(action); },
  };
}
const matchDetails = vm.runInNewContext(`(${source.slice(start, end)})`, {
  listingEvidenceRequest: job => ({id: job.id}),
  element: node, showBoardSalary: () => false, showSavedSearchContext: show,
  showListingDateEvidence() {}, showListingProvenance() {}, showListingEmailLinks() {},
  api: async route => route === '/api/listing-salary-evidence' ? {search_context_status: 'omitted_size_limit'} : {},
});
(async () => {
  for (const score of [null, 0.8]) {
    const incomplete = matchDetails({job: {id: 'fixture'}, score, matched: []}, {});
    assert.ok(incomplete.items.some(item => item.cls === 'review-label' && /phrases are unavailable/.test(item.text)));
    assert.ok(!incomplete.items.some(item => /None of your qualifications/.test(item.text)));
  }
  const box = matchDetails({job: {id: 'fixture'}, score: 0, matched: []}, {});
  assert.ok(box.items.some(item => /None of your qualifications/.test(item.text)));
  const explanation = box.items.find(item => item.cls === 'match-explanation');
  assert.match(explanation.items[1].text, /word for word/);
  assert.match(explanation.items[2].text, /Neither score predicts/);
  box.open = true;
  for (const action of box.events.toggle) await action();
  const evidence = box.items.find(item => item.cls === 'salary-evidence');
  assert.ok(evidence.items.some(item => /could not be retained/.test(item.text)));
  console.log('Saved search context UI checks passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
