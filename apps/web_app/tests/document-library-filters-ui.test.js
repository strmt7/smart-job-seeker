const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const lines = fs.readFileSync('apps/web_app/web/app.js','utf8').split('\n');
const context = vm.createContext({});
for (const name of ['documentPreparationStatus','documentMatchesFilter']) {
  vm.runInContext(lines.find(line=>line.startsWith(`function ${name}(`)),context);
}
const pdf={id:'a',name:'Résumé.PDF'},docx={id:'b',name:'CV draft.docx'},zip={id:'c',name:'Certificates.zip'};
assert.equal(context.documentMatchesFilter(pdf,'résumé','pdf'),true);
assert.equal(context.documentMatchesFilter(docx,'CV','pdf'),false);
assert.equal(context.documentMatchesFilter(docx,' draft ','convertible'),true);
assert.equal(context.documentMatchesFilter(zip,'','convertible'),false);
assert.equal(context.documentMatchesFilter(pdf,'','templates',{cv_template_id:'a'}),true);
assert.equal(context.documentMatchesFilter(docx,'','templates',{cv_template_id:'a'}),false);
assert.equal(context.documentMatchesFilter(zip,'','all'),true);
assert.match(context.documentPreparationStatus(pdf),/review before attaching/);
assert.match(context.documentPreparationStatus(docx),/Convert to PDF/);
assert.match(context.documentPreparationStatus(zip),/unavailable/);
assert.doesNotMatch(context.documentPreparationStatus(pdf),/ready/i);
console.log('Document library filtering and format checks passed.');

function pagedLibrary() {
  const source = lines.join('\n');
  const lookup = new Map();
  const document = {
    activeElement: null,
    querySelector(selector) {
      if (!lookup.has(selector)) lookup.set(selector, {
        value: '', textContent: '', children: [],
        replaceChildren(fragment) { this.children = fragment.children; },
        append(child) { this.children.push(child); },
        focus() { document.activeElement = this; },
        addEventListener(event, handler) { this[event] = handler; },
      });
      return lookup.get(selector);
    },
    createDocumentFragment: () => ({children: [], append(child) { this.children.push(child); }}),
  };
  const element = (type, message) => ({type, message});
  const docs = Array.from({length: 112}, (_, index) => ({
    id: String(index), name: `${index < 106 ? 'matching' : 'other'}-${index}.${index % 2 ? 'docx' : 'pdf'}`,
  }));
  const state = {documents: docs};
  const rows = document.querySelector('#documents');
  const query = document.querySelector('#document-filter');
  const format = document.querySelector('#document-format-filter');
  const navigation = document.querySelector('#document-pagination');
  const previous = document.querySelector('#document-page-previous');
  const next = document.querySelector('#document-page-next');
  const status = document.querySelector('#document-page-status');
  const view = {document, state, element, currentDocumentTemplates: () => ({cv_template_id: '111'}), documentRow: doc => doc.id};
  vm.createContext(view);
  const section = (start, end) => {
    const from = source.indexOf(start), to = source.indexOf(end, from);
    assert.ok(from >= 0 && to > from, `Missing source section: ${start} → ${end}`);
    return source.slice(from, to);
  };
  vm.runInContext(section('const DOCUMENTS_PER_PAGE', 'let documentLibrarySequence'), view);
  vm.runInContext(lines.find(line => line.startsWith('function documentMatchesFilter(')), view);
  vm.runInContext(section('function unreadableDocumentMessage(', 'async function refresh()'), view);
  vm.runInContext(section('function renderDocuments()', 'function documentRow('), view);
  vm.runInContext(section("document.querySelector('#document-filter').addEventListener", 'function selectVisibleJobs()'), view);
  const expectRows = expected => assert.deepEqual(Array.from(rows.children), expected.map(doc => doc.id));

  view.renderDocuments();
  expectRows(docs.slice(0, 50));
  assert.equal(status.textContent, 'Page 1 of 3');
  assert.equal(previous.disabled, true);
  assert.equal(navigation.hidden, false);
  next.focus();
  next.click();
  expectRows(docs.slice(50, 100));
  assert.equal(document.activeElement, next);
  next.click();
  expectRows(docs.slice(100));
  assert.equal(document.activeElement, previous);
  assert.equal(next.disabled, true);

  query.value = ' matching ';
  query.input();
  expectRows(docs.slice(0, 50));
  format.value = 'pdf';
  format.change();
  const pdfs = docs.slice(0, 106).filter(doc => doc.name.endsWith('.pdf'));
  expectRows(pdfs.slice(0, 50));
  assert.equal(document.querySelector('#document-count').textContent, 'Your documents (53 of 112)');
  next.focus();
  next.click();
  expectRows(pdfs.slice(50));
  state.documents = docs.slice(0, 6);
  view.renderDocuments();
  expectRows(pdfs.slice(0, 3));
  assert.equal(navigation.hidden, true);
  assert.equal(document.activeElement, query);
  query.value = 'missing';
  query.input();
  assert.equal(rows.children[0].message, 'No documents match these filters.');
  state.documents = docs;
  query.value = '';
  format.value = 'templates';
  format.change();
  expectRows(docs.slice(-1));

  const warning = document.querySelector('#document-library-warning');
  state.unreadable_documents = 2;
  view.renderDocuments();
  assert.equal(warning.textContent, '2 saved documents could not be read.');
  assert.equal(document.querySelector('#document-count').textContent, 'Your documents (1 of 112 available)');
  state.documents = [];
  state.unreadable_documents = 1;
  view.renderDocuments();
  assert.equal(warning.textContent, '1 saved document could not be read.');
  assert.equal(document.querySelector('#document-library-empty').hidden, true);
  state.unreadable_documents = 0;
  view.renderDocuments();
  assert.equal(warning.textContent, '');
  assert.equal(document.querySelector('#document-library-empty').hidden, false);
}
pagedLibrary();

async function scopedLibraryRefresh() {
  const source = lines.join('\n');
  const start = source.indexOf('async function refreshDocumentLibrary()');
  const end = source.indexOf('\ndocument.querySelector(\'#document-filter\')', start);
  const pending = [], rendered = [], templates = [];
  const select = {cv_template_id:{value:'unsaved-cv'}, cover_template_id:{value:'unsaved-letter'}};
  const context = {
    stateRefreshIssued: 0, documentLibrarySequence: 0, documentLibraryTemplates: null,
    state: {jobs: [{id:'existing-job'}], documents: []}, profileLoaded: true,
    readWorkspace: path => {
      assert.equal(path, '/api/documents/library');
      return new Promise(resolve => pending.push(resolve));
    },
    document: {querySelector: () => ({elements:select})},
    setTemplateOptions: (_, value) => templates.push(value),
    renderDocuments: () => rendered.push(context.state.documents.map(doc => doc.id)),
  };
  const templatesStart = source.indexOf('function renderProfileTemplates(');
  vm.runInNewContext(source.slice(templatesStart,source.indexOf('function renderProfileEditor(',templatesStart)), context);
  const countStart = source.indexOf('function unreadableDocumentCount(');
  vm.runInNewContext(source.slice(countStart, source.indexOf('async function refresh()', countStart)), context);
  const load = vm.runInNewContext(`(${source.slice(start,end)})`, context);
  const first = load(), second = load();
  const library = id => ({documents:[{id}], templates:{cv_template_id:id,cover_template_id:null}});
  pending[1]({...library('newer'), unreadable_documents: 3});
  await second;
  pending[0](library('older'));
  await first;
  assert.deepEqual(rendered, [['newer']]);
  assert.deepEqual(templates, ['unsaved-cv','unsaved-letter']);
  assert.deepEqual(context.state.jobs, [{id:'existing-job'}]);
  assert.equal(context.state.unreadable_documents, 3);
  const third = load();
  context.documentLibrarySequence = ++context.stateRefreshIssued;
  pending[2](library('older than dashboard'));
  await third;
  assert.deepEqual(rendered, [['newer']]);
  const malformed = load();
  pending[3]({...library('invalid count'), unreadable_documents: -1});
  await assert.rejects(malformed, /Invalid document library count/);
  assert.equal(context.state.unreadable_documents, 3);
}
scopedLibraryRefresh().catch(error => { console.error(error); process.exitCode = 1; });
