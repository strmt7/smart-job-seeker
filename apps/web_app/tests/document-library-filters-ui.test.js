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
  const load = vm.runInNewContext(`(${source.slice(start,end)})`, context);
  const first = load(), second = load();
  const library = id => ({documents:[{id}], templates:{cv_template_id:id,cover_template_id:null}});
  pending[1](library('newer'));
  await second;
  pending[0](library('older'));
  await first;
  assert.deepEqual(rendered, [['newer']]);
  assert.deepEqual(templates, ['unsaved-cv','unsaved-letter']);
  assert.deepEqual(context.state.jobs, [{id:'existing-job'}]);
  const third = load();
  context.documentLibrarySequence = ++context.stateRefreshIssued;
  pending[2](library('older than dashboard'));
  await third;
  assert.deepEqual(rendered, [['newer']]);
}
scopedLibraryRefresh().catch(error => { console.error(error); process.exitCode = 1; });
