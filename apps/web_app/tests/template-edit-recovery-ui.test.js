const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const {test}=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const textCheck=source.split('\n').find(line=>line.startsWith('function templateTextCheck('));assert.ok(textCheck);
const coverage=source.match(/^function pdfExtractionCoverageNotice\(coverage\) \{[\s\S]*?^\}/m)?.[0];assert.ok(coverage);
const a=source.indexOf('let templateEditRecovering=false;'),b=source.indexOf('\nvoid recoverPendingTemplateEdit()',a);assert.ok(a>=0 && b>a);
async function fixture(active,saved){const storage=new Map(saved?[['waypoint-template-edit',saved]]:[]),calls=[],notices=[];const context={sessionStorage:{getItem:k=>storage.get(k)||null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},api:async(path)=>{calls.push(path);return {task_id:active}},followTemplateEdit:async task=>{calls.push(task);storage.delete('waypoint-template-edit');return {pdf_name:'fixture.pdf'}},refreshDocumentLibrary:async()=>{},notify:text=>notices.push(text)};const recover=vm.runInNewContext(`${coverage}\n${textCheck}\n${source.slice(a,b)}; recoverPendingTemplateEdit`,context);return {result:await recover(),calls,notices,storage};}
(async()=>{let f=await fixture('new-task','old-task');assert.equal(f.result,true);assert.deepEqual(f.calls,['/api/documents/edit-template-pending','new-task']);assert.equal(f.storage.size,0);assert.equal(f.notices.length,1);f=await fixture(null,'saved-task');assert.equal(f.calls[1],'saved-task');f=await fixture(null,null);assert.equal(f.result,false);console.log('Template edit recovery UI checks passed.');})().catch(e=>{console.error(e);process.exitCode=1;});

const archiveCode = source.slice(source.indexOf('const templateArchiveKey'), source.indexOf('function templateTextCheck'));
const editKey = 'waypoint-template-edit';
const archiveKey = 'waypoint-template-archive';

function archiveFixture(storage, replies) {
  const control = {hidden: true, disabled: false};
  const status = {textContent: ''};
  const calls = [];
  const context = {
    sessionStorage: {
      getItem: key => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, value),
      removeItem: key => storage.delete(key),
    },
    document: {querySelector: selector => selector === '#resume-template-archive' ? control : status},
    setTimeout: resolve => resolve(),
    api: async (path, body) => {
      calls.push([path, body.task_id]);
      const reply = replies.shift();
      if (reply instanceof Error) throw reply;
      return reply;
    },
  };
  const actions = vm.runInNewContext(`${archiveCode}\n({followTemplateEdit, retryTemplateArchive, updateTemplateArchiveControl})`, context);
  return {control, status, calls, ...actions};
}

test('A published edit keeps only the job record retry across reload', async () => {
  const task = 'reviewed-edit';
  const storage = new Map([[editKey, task]]);
  const waiting = {status: 'complete', record_saved: false, record_retryable: true, pdf_id: 'saved-pdf'};
  const first = archiveFixture(storage, [{status: 'running'}, waiting]);
  assert.equal((await first.followTemplateEdit(task)).pdf_id, 'saved-pdf');
  assert.equal(storage.has(editKey), false);
  assert.equal(storage.get(archiveKey), task);
  assert.equal(first.control.hidden, false);

  const reloaded = archiveFixture(storage, [waiting, {status: 'complete', record_saved: true}]);
  reloaded.updateTemplateArchiveControl();
  assert.equal(reloaded.control.hidden, false);
  await reloaded.retryTemplateArchive();
  assert.match(reloaded.status.textContent, /try again/);
  assert.equal(reloaded.control.hidden, false);
  await reloaded.retryTemplateArchive();
  assert.equal(reloaded.control.hidden, true);
  assert.equal(reloaded.control.disabled, false);
  assert.equal(storage.has(archiveKey), false);
  assert.equal(reloaded.status.textContent, 'Job record saved for the edited template.');
  assert.deepEqual(reloaded.calls, [
    ['/api/documents/edit-template-status', task],
    ['/api/documents/edit-template-status', task],
  ]);
});

test('Retry leaves the active edit alone and explains when its saved files remain', async () => {
  const storage = new Map([[editKey, 'new-edit'], [archiveKey, 'old-edit']]);
  const fixture = archiveFixture(storage, [new Error('Network failed'), new Error('Template edit not found')]);
  await fixture.retryTemplateArchive();
  assert.equal(fixture.control.hidden, false);
  await fixture.retryTemplateArchive();
  assert.equal(fixture.control.hidden, true);
  assert.equal(storage.get(editKey), 'new-edit');
  assert.match(fixture.status.textContent, /edited files are still saved/);
});

test('A fresh app page restores the archive pointer from the saved workspace', async () => {
  const storage = new Map();
  const statuses = [];
  const recover = vm.runInNewContext(`
    const templateArchiveKey = '${archiveKey}';
    ${source.slice(a, b)}
    recoverPendingTemplateEdit;
  `, {
    api: async () => ({task_id: null, archive_task_id: 'saved-edit'}),
    sessionStorage: {
      getItem: key => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, value),
    },
    updateTemplateArchiveControl: () => statuses.push(storage.get(archiveKey)),
  });
  assert.equal(await recover(), false);
  assert.equal(storage.has(editKey), false);
  assert.equal(storage.get(archiveKey), 'saved-edit');
  assert.deepEqual(statuses, ['saved-edit']);
});
