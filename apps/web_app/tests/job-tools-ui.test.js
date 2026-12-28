const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const { setupJobTools } = require('../web/layout.js');

const markup = fs.readFileSync('apps/web_app/web/index.html', 'utf8');
const search = markup.match(/<form id="web-search">([\s\S]*?)<\/form>/)[1];
assert.equal(search.match(/<button type="submit"/g).length, 1);
let focused;
function control(extra = {}) {
  return Object.assign(new EventTarget(), {
    focus() { focused = this; },
    setAttribute(name, value) { this[name] = value; },
    scrollIntoView() {},
    click() { this.dispatchEvent(new Event('click')); },
  }, extra);
}
const providers = [...search.matchAll(/<button type="button" [^>]*data-provider="([^"]+)"/g)]
  .map(([, provider]) => control({ dataset: { provider } }));
assert.deepEqual(providers.map(p => p.dataset.provider), ['https://freeserp.ai/', 'https://wiby.me/']);
assert.match(search, /data-provider="https:\/\/freeserp\.ai\/" data-freshness/);
providers[0].dataset.freshness = '';
const recent = control({ checked: false });
const freshOption = control({ querySelector: () => recent });
const tools = control({ tagName: 'DETAILS' });
const provider = control({ value: '' });
const visibility = { value: 'active' };
const checked = [];
const count = {};
const batchHint = control();
const fields = {
  '#batch-provider': batchHint,
  '#freshness-option': freshOption,
  '#provider-url': provider,
  '#active-filter-count': count,
  '.filters-panel': control({
    querySelector: name => name === '#job-visibility-filter' && visibility,
    querySelectorAll: name => name === 'input:checked' && checked,
  }),
};
const shortcuts = [
  ['open-job-search', '#web-search input[name="query"]'],
  ['open-add-job', '#manual-job-form input[name="url"]'],
];
const returns = shortcuts.map(([id, selector]) => {
  assert.ok(markup.includes(`data-return-to="${id}"`));
  const panel = control({ tagName: 'DETAILS', parentElement: tools });
  fields['#' + id] = control({ textContent: id === 'open-job-search' ? 'Find jobs' : 'Add job' });
  fields[selector] = control({ parentElement: panel, closest: () => panel, value: 'draft' });
  return control({ dataset: { returnTo: id }, closest: () => tools });
});
setupJobTools({
  querySelector: name => fields[name],
  getElementById: id => fields['#' + id],
  querySelectorAll: name => ({ '.jobs-return': returns, '#provider-options button': providers })[name],
});
shortcuts.forEach(([id, selector], i) => {
  fields['#' + id].click();
  assert.equal(focused, fields[selector]);
  assert.ok(tools.open && focused.parentElement.open);
  returns[i].click();
  assert.equal(tools.open, false);
  assert.equal(focused, fields['#' + id]);
  assert.equal(fields[selector].value, 'draft');
});
assert.equal(provider.value, '');
assert.equal(freshOption.hidden, true);
provider.value = 'https://FreeSerp.AI';
provider.dispatchEvent(new Event('input'));
assert.equal(freshOption.hidden, false);
assert.equal(providers[0]['aria-pressed'], 'true');
recent.checked = true;
providers[1].click();
assert.equal(freshOption.hidden, true);
assert.equal(recent.checked, false);
providers[0].click();
recent.checked = true;
provider.value = 'https://freeserp.ai.example/';
provider.dispatchEvent(new Event('input'));
assert.equal(freshOption.hidden, true);
assert.equal(recent.checked, false);
providers[1].click();
assert.equal(provider.value, 'https://wiby.me/');
assert.equal(batchHint.textContent,'Search with wiby.me.');
assert.deepEqual(providers.map(p => p['aria-pressed']), ['false', 'true']);
provider.value = 'https://search.example.invalid/';
provider.dispatchEvent(new Event('input'));
assert.deepEqual(providers.map(p => p['aria-pressed']), ['false', 'false']);
provider.disabled = true;
providers[0].click();
assert.equal(provider.value, 'https://search.example.invalid/');
assert.deepEqual(providers.map(p => p['aria-pressed']), ['false', 'false']);
assert.equal(count.textContent, '');
visibility.value = 'all';
checked.push({});
fields['.filters-panel'].dispatchEvent(new Event('change'));
assert.equal(count.textContent, '1 active');
checked.pop();
fields['.filters-panel'].dispatchEvent(new Event('change'));
assert.equal(count.textContent, ''); // The visible list picker is separate from the hidden filters.

// A filtered list and a genuinely empty workspace have different next steps.
const script = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const render = script.match(/^function renderSelectedJob\([^]*?^}/m)[0];
const element = (tag, textContent) => control({
  tag, textContent, dataset: {}, children: [],
  append(...items) { this.children.push(...items); },
  replaceChildren(...items) { this.children = items; },
  querySelector() { return null; },
  addEventListener(type, handler) { this[type] = handler; },
});
const panel = element('div');
const intake = { querySelector: () => control() };
const state = { jobs: [], documents: [] };
const visits = [];
const renderSelectedJob = vm.runInNewContext(`(${render})`, {
  state, element, returnToSavedJobs() {},
  setWorkspaceView: view => visits.push(view),
  focusWorkspaceRegion: region => visits.push(region),
  document: {
    querySelector: key => ({ '#selected-job': panel, '#selected-job-status': {}, '#document-intake': intake })[key],
    getElementById: id => fields['#' + id],
  },
});
renderSelectedJob(null, false, 0);
const welcome = panel.children[0];
const action = name => welcome.children.find(item => item.children[0]?.textContent === name);
action('Find jobs').click();
assert.equal(focused, fields['#web-search input[name="query"]']);
action('Add job').click();
assert.equal(focused, fields['#manual-job-form input[name="url"]']);
action('Add your CV').click();
assert.ok(intake.open);
assert.deepEqual(visits, ['documents', 'workspace-pane']);
action('Your profile').click();
assert.deepEqual(visits.slice(-2), ['profile', 'workspace-pane']);
state.documents.push({});
renderSelectedJob(null, false, 0);
assert.ok(!panel.children[0].children.some(button => button.dataset.icon === 'file'));
state.jobs.push({});
renderSelectedJob(null, false, 0);
assert.equal(panel.children[0].textContent, 'Back to jobs');
