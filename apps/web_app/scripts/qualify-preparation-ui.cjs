// Fictional saved-page qualification in the compiled local app. Run in the owned
// job created by tools/qualify_preparation_ui.py.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {spawn} = require('node:child_process');
const {createHash} = require('node:crypto');
const net = require('node:net');
const {setTimeout: delay} = require('node:timers/promises');

const [root, app, engine, playwright, mode] = process.argv.slice(2);
const reopenOnly = mode === '--reopen-only';
const recoverOnly = mode === '--recover-only';
const renderedStop = mode === '--strata-stop';
const renderedPrepare = mode === '--strata-prepare';
assert(mode === undefined || reopenOnly || recoverOnly || renderedStop || renderedPrepare);
if (renderedStop || renderedPrepare) {
  assert.equal(process.env.SJS_STRATA_REHEARSAL, '1');
  assert.equal(process.env.WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY, '1');
  assert(path.isAbsolute(process.argv[7]));
}
for (const file of [root, app, engine, playwright]) assert(path.isAbsolute(file));
assert.equal(process.env.WAYPOINT_WORKSPACE_DIR, path.join(root, 'workspace'));
assert.equal(process.env.WAYPOINT_PREPARATION_UI_ROOT, root);
const display = reopenOnly || recoverOnly
  ? fs.mkdtempSync(path.join(root,reopenOnly ? 'review-display-' : 'interruption-recovery-'))
  : root;
const {chromium} = require(playwright);
const fixture = JSON.parse(fs.readFileSync(path.join(root, 'fixture.private.json'), 'utf8'));
const scenario = process.env.WAYPOINT_PREPARATION_UI_CASE;
const unavailableModel = ['history-review','contacts-review','mixed-review'].includes(scenario);
const historyOnly = scenario === 'history' || scenario === 'history-review';
const contactsOnly = scenario === 'contacts' || scenario === 'contacts-review';
const mixed = scenario === 'mixed' || scenario === 'mixed-review';
const withFrozenInputs = historyOnly || contactsOnly || mixed;
if (renderedPrepare) assert(withFrozenInputs && !unavailableModel);
const frozenInputs = fixture.candidate_inputs;
if (mixed) assert(frozenInputs, 'Missing seeded mixed candidate inputs');
const withHistory = frozenInputs?.history ?? historyOnly;
const withContacts = frozenInputs?.contacts ?? (contactsOnly || scenario === 'complete' || scenario === 'interrupt');
const frozenDocuments = frozenInputs?.documents ?? [];
const documentSelections = withFrozenInputs ? frozenDocuments.map(document => document.selection) : [{
  document_id:fixture.pdf_id, role:'cv', purpose:'', visual_attempt:fixture.check_id,
}];

const sha = bytes => createHash('sha256').update(bytes).digest('hex');

function isListening(port) {
  return new Promise((resolve, reject) => {
    const socket = net.connect({host:'127.0.0.1',port});
    socket.setTimeout(1500);
    const done = (error, listening) => {
      socket.destroy();
      if (error) reject(error);
      else resolve(listening);
    };
    socket.once('connect', () => done(null, true));
    socket.once('timeout', () => done(new Error('The loopback listener could not be checked')));
    socket.once('error', error => done(error.code === 'ECONNREFUSED' ? null : error, false));
  });
}

function isRunning(pid) {
  try { process.kill(pid, 0); return true; }
  catch (error) {
    if (error.code === 'ESRCH') return false;
    throw error;
  }
}

function readOwner(file) {
  // Windows creation tokens are u64 values. Keep their exact JSON bytes.
  return JSON.parse(fs.readFileSync(file,'utf8'),(key,value,context) =>
    key === 'creation_token' ? context?.source : value);
}

function attemptRecord(task) {
  assert.match(task,/^[a-f0-9]{32}$/);
  const records = path.join(root,'workspace','application-records');
  const matches = fs.readdirSync(records,{withFileTypes:true})
    .filter(entry => entry.isDirectory() && entry.name.endsWith('-'+task));
  assert.equal(matches.length,1,'Missing unique owned application record');
  return path.join(records,matches[0].name);
}

function verifiedCheckpoint(record, file) {
  const bytes = fs.readFileSync(path.join(record,'answers',file));
  const progress = JSON.parse(bytes);
  assert.equal(progress.scope,'partial_entry_checkpoint');
  assert.equal(progress.final_review,false);
  assert.equal(progress.fields.length,1);
  const field = progress.fields[0];
  assert.equal(field.status,'visually_matched');
  assert.equal(field.native_verified,true);
  assert.match(field.image,/^[0-9]{4}\.png$/);
  assert.equal(sha(fs.readFileSync(path.join(record,'screenshots',field.image))),field.sha256);
  return {file,sha256:sha(bytes),entry_index:progress.entry_index,label:field.label};
}

async function within(promise, ms, label) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(label)), ms);
  });
  try {
    return await Promise.race([promise, timeout]);
  } finally {
    clearTimeout(timer);
  }
}

const backendActivity = [];
async function launchWorkspace() {
  const child = spawn(app, ['--headless'], {windowsHide:true, stdio:['pipe','pipe','pipe']});
  let errorTail = '';
  let output = '';
  const exited = new Promise((resolve, reject) => {
    child.once('error', reject);
    // Wait for stdout to drain before checking the shutdown observations.
    child.once('close', (code, signal) => resolve({code, signal}));
  });
  const ready = new Promise((resolve) => {
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', chunk => {
      output = (output + chunk).slice(-8192);
      const match = /^Smart Jobseeker: (http:\/\/127\.0\.0\.1:\d+\/#\w{64})\s*$/m.exec(output);
      if (match) resolve(match[1]);
    });
    child.stderr.setEncoding('utf8');
    child.stderr.on('data', chunk => { errorTail = (errorTail + chunk).slice(-2200); });
  });
  const close = async () => {
    child.stdin.end();
    const result = await within(exited, 20000, 'The compiled app did not close after its lifetime pipe closed');
    assert.equal(result.code, 0, errorTail);
    if (renderedStop) {
      const reports = [...output.matchAll(/^Workspace activity: (\{[^\r\n]+\})\r?$/gm)];
      assert.equal(reports.length, 1, 'Expected one backend shutdown report');
      backendActivity.push(JSON.parse(reports[0][1]));
    }
  };
  try {
    const url = await within(Promise.race([ready, exited.then(result => {
      throw new Error(`Compiled app exited during startup (${result.code}): ${errorTail}`);
    })]), 30000, 'The compiled app did not open its fictional workspace');
    const interrupt = async () => {
      assert.equal(child.exitCode, null, 'The workspace already exited');
      assert(child.kill('SIGKILL'), 'Could not terminate the owned workspace process');
      const result = await within(exited, 20000, 'The interrupted workspace did not exit');
      assert(result.code !== 0, 'The interrupted workspace exited normally');
    };
    return {url, close, interrupt, pid:child.pid};
  } catch (error) {
    await close();
    throw error;
  }
}

async function qualify() {
  let interrupted;
  if (recoverOnly) {
    assert(withFrozenInputs && !unavailableModel);
    const receipt = JSON.parse(fs.readFileSync(path.join(root,'qualification.private.json'),'utf8'));
    const cutoff = receipt.steps.find(step => step.name === 'ui')?.interruption;
    assert.equal(cutoff?.reason,'host_ram_reserve');
    assert.equal(cutoff.owned_tree_drained,true);
    const {task_id} = JSON.parse(fs.readFileSync(path.join(root,'started.private.json'),'utf8'));
    const record = attemptRecord(task_id);
    const answers = path.join(record,'answers');
    const checkpoints = (fs.existsSync(answers) ? fs.readdirSync(answers) : [])
      .filter(file => /^progress-entries-[0-9]{3}\.json$/.test(file))
      .map(file => verifiedCheckpoint(record,file))
      .sort((a,b) => a.entry_index - b.entry_index);
    interrupted = {task_id,record,checkpoints,
      capture:readOwner(path.join(record,'capture-owner.json')),
      model:readOwner(path.join(record,'model-session.json'))};
  }
  const isolated = renderedStop || renderedPrepare
    ? require('./isolated-preparation.cjs').controller(root, fixture, chromium, process.argv[7],
        renderedPrepare ? {withHistory, withContacts, documentSelections} : null) : null;
  let workspace = await launchWorkspace();
  let browser, evidence;
  const external = [], errors = [];
  try {
    browser = isolated ? await isolated.launch() : await chromium.launch({
      executablePath:engine, headless:true,
      args:['--disable-background-networking','--disable-component-update',
            '--no-first-run','--no-default-browser-check','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1'],
    });
    const openPage = async ({url}, reopened = false) => {
      const origin = new URL(url).origin;
      const page = await browser.newPage({viewport:{width:1150,height:950}});
      page.on('pageerror', error => errors.push(error.message.replace(/#[a-f0-9]{64}/g,'#[redacted]')));
      if (isolated) await isolated.bind(page, url, reopened);
      else await page.route('**/*', route => {
        const request = route.request();
        if (new URL(request.url()).origin === origin) return route.continue();
        external.push(request.resourceType());
        return route.abort();
      });
      await page.goto(url, {waitUntil:'domcontentloaded'});
      return page;
    };
    let page = await openPage(workspace);
    const api = async (route, data) => {
      const result = await page.evaluate(async ({route,data,token}) => {
        const response = await fetch(route, {
          method:'POST',
          headers:{'Content-Type':'application/json','X-Workspace-Token':token},
          body:JSON.stringify(data),
        });
        return {ok:response.ok,status:response.status,body:await response.json()};
      }, {route,data,token:new URL(workspace.url).hash.slice(1)});
      if (!result.ok) {
        throw Object.assign(new Error(result.body.error || 'Local workspace request failed'),
          {httpStatus:result.status});
      }
      return result.body;
    };
    const readSourceState = async (route, selection, deadline) => {
      for (;;) {
        try {
          return await api(route,selection);
        } catch (error) {
          if (error.httpStatus !== 503 || performance.now() >= deadline) throw error;
          await delay(500);
        }
      }
    };
    const openJob = async () => {
      await page.getByRole('heading',{name:'Fictional preparation role',level:2,exact:true}).waitFor();
      await page.locator('#jobs summary').filter({hasText:/^More options$/}).click();
      const copy = page.locator('#jobs .job-tool[data-section="copytools"]');
      if (!(await copy.evaluate(node => node.open))) await copy.locator(':scope > summary').click();
    };
    const responseFor = endpoint => page.waitForResponse(response =>
      response.request().method() === 'POST' && new URL(response.url()).pathname === endpoint);

    const verifyInterrupted = async ({task_id,record,checkpoints,capture,model}) => {
      assert.equal(capture.task_id,task_id);
      assert.equal(model.parent_pid,capture.pid);
      assert.equal(model.engine,'llama.cpp');
      assert.equal(model.mode,'private');
      assert(Number.isSafeInteger(model.port) && model.port > 0 && model.port <= 65535);
      const recoveryEnd = performance.now() + 45000;
      let pending;
      do {
        pending = await readSourceState('/api/job-source/pending',{include_last:false},recoveryEnd);
        if (!pending.cleanup) break;
        assert.notEqual(pending.cleanup.status,'unverified',JSON.stringify(pending.cleanup));
        await delay(500);
      } while (performance.now() < recoveryEnd);
      assert.equal(pending.active,false);
      assert.equal(pending.cleanup,undefined);
      const restored = await readSourceState('/api/job-source/status',{job_id:fixture.job_id},recoveryEnd);
      assert.equal(restored.attempt_id,task_id);
      assert.equal(restored.status,'interrupted');
      assert.equal(restored.record_saved,false);
      assert.equal(restored.result,undefined);
      const retained = restored.retained_preparation;
      assert.equal(retained?.status,'saved');
      assert.equal(retained.name,'interrupted-preparation-manifest.json');
      const retainedPath = path.join(record,retained.name);
      const retainedBytes = fs.readFileSync(retainedPath);
      assert.equal(retained.bytes,retainedBytes.length);
      assert.equal(retained.sha256,sha(retainedBytes));
      const manifest = JSON.parse(retainedBytes);
      assert.equal(manifest.scope,'retained_files_at_recovery');
      assert.equal(manifest.attempt_id,task_id);
      assert.equal(manifest.request_sha256,capture.request_sha256);
      assert.equal(manifest.run_status,'interrupted');
      assert.equal(manifest.final_review_recorded,false);
      assert.equal(Object.keys(manifest.files).length,retained.files);
      assert(manifest.files['original-job.json']);
      for (const [name,file] of Object.entries(manifest.files)) {
        assert(name.split('/').every(part => /^[a-z0-9.-]+$/i.test(part) && part !== '..'));
        const bytes = fs.readFileSync(path.join(record,name));
        assert.equal(bytes.length,file.bytes);
        assert.equal(sha(bytes),file.sha256);
      }
      for (const checkpoint of checkpoints) {
        assert.equal(manifest.files['answers/'+checkpoint.file]?.sha256, checkpoint.sha256);
      }
      const details = await api('/api/attempts/source-page-details',{id:fixture.job_id,attempt_id:task_id});
      assert.deepEqual(details.details.retained_preparation,retained);
      const changedBytes = Buffer.from(retainedBytes);
      changedBytes[0] ^= 1;
      try {
        fs.writeFileSync(retainedPath,changedBytes);
        const changed = await api('/api/job-source/status',{job_id:fixture.job_id});
        assert.equal(changed.status,'interrupted');
        assert.equal(changed.retained_preparation.status,'unavailable');
        assert.equal(changed.record_saved,false);
      } finally {
        fs.writeFileSync(retainedPath,retainedBytes);
      }
      const original = await readSourceState('/api/job-source/status',
        {job_id:fixture.job_id,completed_copy:true},recoveryEnd);
      assert.equal(original.attempt_id,fixture.copy_id);
      assert.equal(original.status,'complete');
      assert.equal(original.result.archive_inventory_sha256,fixture.archive_inventory_sha256);
      for (const checkpoint of checkpoints) {
        assert.deepEqual(verifiedCheckpoint(record,checkpoint.file),checkpoint);
      }
      assert(!isRunning(capture.pid) && !isRunning(model.pid),'An interrupted worker remains active');
      assert(!(await isListening(model.port)),'The interrupted model listener remains active');
      assert(!fs.existsSync(path.join(record,'capture-scratch')));
      assert(!fs.existsSync(path.join(record,'model-runtime')));
      await page.waitForFunction(() => document.querySelector('.source-copy-status')?.textContent.includes('ended before'));
      assert.match(await page.locator('.source-copy-status').textContent(), /Retained files are listed/);
      await page.locator('.source-copy').screenshot({path:path.join(display,'interrupted-preparation.private.png')});
      if (checkpoints.length) {
        await page.locator('#jobs summary').filter({hasText:/^Application records$/}).click();
        const attempt = page.locator('.attempt-entry').filter({hasText:path.basename(record)});
        const response = responseFor('/api/attempts/answers');
        await attempt.getByRole('button',{name:'View answer history',exact:true}).click();
        const history = await (await response).json();
        assert.deepEqual(history.preparation.items,checkpoints.map(({entry_index,label}) => ({
          entry_index,label,matched_at_capture:true,
        })));
        const heading = page.getByText('Saved preparation entries',{exact:true});
        const entries = attempt.locator('.answer-history-entry').filter({has:heading});
        await heading.waitFor({state:'visible'});
        assert.equal(await entries.getByText(/Visual and form checks matched at capture/).count(),checkpoints.length);
        await entries.screenshot({path:path.join(display,'saved-preparation-entries.private.png')});
        await page.setViewportSize({width:390,height:844});
        await entries.screenshot({path:path.join(display,'saved-preparation-entries-narrow.private.png')});
      }
      assert.deepEqual(external,[]);
      assert.deepEqual(errors,[]);
      return {task_id,terminal:restored.status,original_source:original.attempt_id,
        checkpoints,displayed_entry_count:checkpoints.length,retained,workspace_reopened:true,workers_exited:true,listener_closed:true,
        cleanup_pending:false,rendered_external_requests:external.length,page_errors:errors.length};
    };

    async function verifyScreenshot(detail, button, expected) {
      await detail.getByRole('button',{name:button,exact:true}).click();
      const image = detail.locator('img.attempt-screenshot:visible');
      await image.waitFor({state:'visible'});
      const {src,width,height} = await image.evaluate(async node => {
        await node.decode();
        return {src:node.currentSrc,width:node.naturalWidth,height:node.naturalHeight};
      });
      assert(src.startsWith('data:image/png;base64,'));
      const hash = createHash('sha256').update(Buffer.from(src.split(',')[1],'base64')).digest('hex');
      assert.equal(hash,expected.sha256);
      if (expected.final_summary?.document_image) {
        const size = expected.final_summary.document_image;
        assert.deepEqual([width,height],[size.width,size.height]);
      }
      return hash;
    }

    // Check the saved record through its own workspace after process restart.
    // An earlier answer may have changed while opening a later conditional field.
    const verifyChangedEntry = async preview => {
      const {fields,sections} = preview.rehearsal;
      const stop = sections?.at(-1);
      if (stop?.reason !== 'field_changed' || !Object.hasOwn(stop,'changed_entry')) return;
      assert.equal(stop.status,'stopped');
      assert.equal(stop.view,preview.views.length);
      assert(Number.isSafeInteger(stop.changed_entry) && stop.changed_entry > 0);
      const entry = fields[stop.changed_entry - 1];
      assert.equal(entry.status,'changed_after_entry');
      assert.equal(entry.native_verified,false);
      assert(Number.isSafeInteger(entry.view) && entry.view > 0 && entry.view <= stop.view);
      const detail = page.locator('.source-copy');
      const select = detail.getByLabel('Saved page view',{exact:true});
      if (stop.view > 1) assert.equal(await select.inputValue(),String(entry.view - 1));
      const suffix = ' · Check this answer again. It may have changed.';
      const warning = detail.locator('.review-label').filter({hasText:suffix});
      await warning.waitFor({state:'visible'});
      const message = await warning.textContent();
      assert(message.endsWith(suffix));
      const label = message.slice(0,-suffix.length);
      assert(label);
      const key = entry.summary_key;
      if (key?.sections && key.label) {
        const caption = [...key.sections,key.label].join(' · ');
        if (caption.length <= 160 && !/[\p{Cc}\p{Cf}]|\s\s/u.test(caption)) assert.equal(label,caption);
      }
      assert.equal(await detail.locator('.source-copy-status').textContent(),
        `Preparation needs review. Recheck ${label} in the saved copy.`);
      const press = name => detail.getByRole('button',{name,exact:true}).click();
      if (stop.view !== entry.view) {
        await press('Where autofill stopped');
        assert.equal(await select.inputValue(),String(stop.view - 1));
        assert.equal(await warning.count(),0);
        await press('Back to field');
        assert.equal(await select.inputValue(),String(entry.view - 1));
      }
      const last = fields.at(-1);
      if (last.status === 'entry_unverified' && last.failure_observation?.status === 'observed'
          && last.view === stop.view && !last.sensitive && last.image && last.image !== entry.image
          && preview.views.at(-1).fields.some(f => f.label === last.label && ['text','select'].includes(f.kind)
            && !f.sensitive && !f.label_truncated && f.control?.selector === last.control?.selector)) {
        await verifyScreenshot(detail,'Last screenshot',last);
        assert(await warning.isVisible());
      }
      const hash = await verifyScreenshot(detail,'Original screenshot',entry);
      assert(await detail.getByAltText(`Saved view of ${label}`,{exact:true}).isVisible());
      assert(await warning.isVisible());
      assert.equal(await detail.getByText('Summary answers verified',{exact:true}).count(),0);
      return {entry:stop.changed_entry,view:entry.view,stopped_view:stop.view,image_sha256:hash};
    };

    const verifyReopened = async terminal => {
      const preview = terminal.result.preview;
      const reopened = await api('/api/job-source/status', {job_id:fixture.job_id});
      assert.equal(reopened.attempt_id,terminal.attempt_id);
      assert.equal(reopened.status,'complete');
      assert.deepEqual(reopened.source_page,terminal.source_page);
      assert.equal(reopened.candidate_snapshot_sha256,terminal.candidate_snapshot_sha256);
      assert.deepEqual(reopened.result.preview.verified_candidate_inputs,preview.verified_candidate_inputs);
      assert.deepEqual(reopened.result.preview.views,preview.views);
      assert.deepEqual(reopened.result.preview.rehearsal,preview.rehearsal);
      if (preview.views.some(view => view.final_review === true)) {
        await page.getByText('Summary answers verified',{exact:true}).waitFor({state:'visible'});
        const state = await page.locator('.source-copy-status').textContent();
        assert.match(state,/^Final review verified/);
      } else if (withFrozenInputs && preview.rehearsal.halted === true) {
        if (unavailableModel) {
          await page.getByText(/Model startup stopped\./).waitFor({state:'visible'});
        }
        await page.waitForFunction(() => document.querySelector('.source-copy-status')?.textContent.startsWith('Preparation needs review.'));
        const state = await page.locator('.source-copy-status').textContent();
        assert.match(state,/^Preparation needs review\./);
      }
      return reopened;
    };

    await openJob();
    if (recoverOnly) return await verifyInterrupted(interrupted);
    if (reopenOnly) {
      assert(withFrozenInputs && !unavailableModel);
      const terminal = JSON.parse(fs.readFileSync(path.join(root,'terminal.private.json'),'utf8'));
      assert.equal(terminal.record_saved,true);
      assert.equal(terminal.result.preview.manifest_sha256,fixture.manifest_sha256);
      const reopened = await verifyReopened(terminal);
      if (!reopened.result.preview.views.some(view => view.final_review === true)) {
        assert.equal(reopened.result.preview.rehearsal.halted,true);
        const memoryStopped = reopened.result.preview.model_admission?.memory?.stop_reason === 'host_memory';
        const memoryNotice = page.getByText(
          'Preparation stopped because system memory ran low. Check the saved form before retrying.',{exact:true});
        if (memoryStopped) await memoryNotice.waitFor({state:'visible'});
        await page.locator('.source-copy').screenshot({path:path.join(display,'manual-reopen.private.png')});
        await page.setViewportSize({width:390,height:844});
        if (memoryStopped) await memoryNotice.waitFor({state:'visible'});
        await page.locator('.source-copy').screenshot({path:path.join(display,'manual-reopen-narrow.private.png')});
        assert.equal((await api('/api/job-source/pending',{include_last:false})).active,false);
        assert.deepEqual(external,[]);
        assert.deepEqual(errors,[]);
        return {terminal:reopened.status,workspace_reopened:true,final_review_displayed:false,
          memory_reason_displayed:memoryStopped,rendered_external_requests:external.length,page_errors:errors.length};
      }
      const captures = reopened.result.preview.views;
      const picker = page.getByRole('combobox',{name:'Saved page view',exact:true});
      assert.equal(await picker.inputValue(),String(captures.length-1));
      await picker.selectOption('0');
      assert.equal(await page.getByText(/^0 contact suggestions/).count(),0);
      await picker.selectOption(String(captures.length-1));
      await page.locator('.source-copy').screenshot({path:path.join(display,'verified-reopen.private.png')});
      await page.setViewportSize({width:390,height:844});
      await page.getByText('Summary answers verified',{exact:true}).waitFor({state:'visible'});
      await page.locator('.source-copy').screenshot({path:path.join(display,'verified-reopen-narrow.private.png')});
      const fullPage = captures.at(-1).final_summary?.document_image?.scope === 'scrolling_root';
      await page.getByRole('button',{name:fullPage ? 'View full page' : 'View overview image',exact:true}).click();
      const image = page.locator('.source-copy-result img.inspectable-image');
      await image.waitFor({state:'visible'});
      await page.waitForFunction(() => document.querySelector('.source-copy-result img.inspectable-image')?.naturalWidth > 0);
      await image.screenshot({path:path.join(display,'review-image-narrow.private.png')});
      assert.equal((await api('/api/job-source/pending',{include_last:false})).active,false);
      assert.deepEqual(external,[]);
      assert.deepEqual(errors,[]);
      return {terminal:reopened.status,workspace_reopened:true,final_review_displayed:true,narrow_image_loaded:true,
        rendered_external_requests:external.length,page_errors:errors.length};
    }
    await page.getByText('Prepare application',{exact:true}).click();
    if (withContacts) await page.getByLabel('Use saved contact details',{exact:true}).check();
    if (withHistory) {
      await page.getByLabel('Use checked career history',{exact:true}).check();
    }
    if (documentSelections.length) {
      await page.getByText('PDFs to attach',{exact:true}).click();
      for (const [index, document] of documentSelections.entries()) {
        await page.getByRole('button',{name:'Add PDF',exact:true}).click();
        const row = page.locator('.source-document-row').nth(index);
        await row.getByRole('combobox',{name:'Document purpose',exact:true}).selectOption(document.role);
        await row.getByRole('combobox',{name:'Selected PDF',exact:true}).selectOption(document.document_id);
        if (document.role === 'supporting') {
          await row.getByLabel('Supporting document purpose',{exact:true}).fill(document.purpose);
        }
        if (document.visual_attempt) {
          await row.getByRole('button',{name:'Find saved visual check',exact:true}).click();
          await row.getByRole('combobox',{name:'Saved visual check',exact:true}).selectOption(document.visual_attempt);
        }
      }
    }
    const startReply = responseFor('/api/job-source/preview-start');
    await page.getByRole('button',{name:'Prepare offline for review',exact:true}).click();
    const reply = await startReply;
    const selection = reply.request().postDataJSON();
    assert.equal(selection.id,fixture.job_id);
    assert.equal(selection.attempt_id,fixture.copy_id);
    assert.equal(selection.rehearse,true);
    assert.equal(Boolean(selection.public_research),false);
    assert.equal(Boolean(selection.use_saved_history),withHistory);
    assert.equal(Boolean(selection.use_saved_contacts),withContacts);
    assert.deepEqual(selection.selected_documents ?? [], documentSelections);
    const started = await reply.json();
    assert.match(started.task_id, /^[a-f0-9]{32}$/, JSON.stringify(started));
    fs.writeFileSync(path.join(root,'started.private.json'),JSON.stringify({task_id:started.task_id}));
    const status = () => api('/api/job-source/status', {task_id:started.task_id});
    let before;
    for (let tries = 0; tries < 100; tries++) {
      before = await status();
      if (unavailableModel && before.status === 'complete') break;
      assert.equal(before.status, 'running', JSON.stringify(before));
      if (before.phase === 'rehearsal') break;
      await delay(150);
    }
    if (before.status === 'running') {
      assert.equal(before.phase,'rehearsal');
      assert.equal(before.preparation.source_attempt_id,fixture.copy_id);
      assert.equal(before.preparation.saved_contacts,withContacts);
      assert.equal(before.preparation.saved_history,withHistory);
      assert.deepEqual(before.preparation.documents,documentSelections.map(document => ({
        document_id:document.document_id,role:document.role,visual_attempt:document.visual_attempt ?? null,
      })));
    }

    if (scenario === 'interrupt' && !renderedStop) {
      const record = attemptRecord(started.task_id);
      const file = 'progress-entries-001.json';
      const checkpoint = path.join(record,'answers',file);
      const end = performance.now() + 1120000;
      while (!fs.existsSync(checkpoint) && performance.now() < end) {
        await delay(1500);
        const result = await status();
        assert.equal(result.status,'running','The workspace stopped before the first verified field');
      }
      const verified = verifiedCheckpoint(record,file);
      const capture = readOwner(path.join(record,'capture-owner.json'));
      const model = readOwner(path.join(record,'model-session.json'));
      assert.equal(capture.parent_pid,workspace.pid);
      assert.equal(capture.task_id,started.task_id);
      assert.equal(model.parent_pid,capture.pid);
      assert.equal(model.engine,'llama.cpp');
      assert.equal(model.mode,'private');
      assert.notEqual(model.session_state,'runtime_closed');
      for (const owner of [capture,model]) {
        assert(Number.isSafeInteger(owner.pid) && owner.pid > 0);
        assert.match(owner.creation_token,/^[1-9][0-9]{0,19}$/);
        assert(isRunning(owner.pid));
      }
      assert(Number.isSafeInteger(model.port) && model.port > 0 && model.port <= 65535);
      assert(await isListening(model.port),'The owned native listener was unavailable before interruption');
      const interrupted = {
        task_id:started.task_id,workspace_pid:workspace.pid,capture,model,checkpoint_sha256:verified.sha256,
      };
      fs.writeFileSync(path.join(root,'interrupted-run.private.json'),JSON.stringify(interrupted,null,2));
      await workspace.interrupt();
      workspace = null;
      await page.close();
      workspace = await launchWorkspace();
      page = await openPage(workspace);
      await openJob();
      const restored = await verifyInterrupted({...interrupted,record,checkpoints:[verified]});
      return {...restored,checkpoint_sha256:verified.sha256};
    }

    if (scenario === 'complete' || withFrozenInputs) {
      const end = performance.now() + (unavailableModel ? 90000 : withFrozenInputs ? 3740000 : 1650000);
      let terminal = before;
      if (withFrozenInputs && !unavailableModel) {
        if (isolated) await page.waitForLoadState('networkidle');
        await page.reload({waitUntil:'domcontentloaded'});
        await openJob();
        terminal = await status();
        assert.equal(terminal.status,'running');
        assert.deepEqual(terminal.preparation,before.preparation);
        const labels = [
          ...(withHistory ? ['checked career history'] : []),
          ...(withContacts ? ['saved contacts'] : []),
          ...(frozenDocuments.length ? [frozenDocuments.length === 1 ? 'Using ' : 'Selected PDFs'] : []),
        ];
        await page.waitForFunction(labels => labels.every(label => document.querySelector('.source-copy-status')?.textContent.includes(label)),labels);
        const screenshot = mixed ? 'reloaded-mixed.private.png' : withHistory ? 'reloaded-history.private.png' : 'reloaded-contacts.private.png';
        await page.locator('.source-copy').screenshot({path:path.join(root,screenshot)});
      }
      while (terminal.status === 'running' && performance.now() < end) {
        await delay(withFrozenInputs ? 5000 : 1250);
        terminal = await status();
      }
      fs.writeFileSync(path.join(root,'terminal.private.json'),JSON.stringify(terminal,null,2));
      assert.equal(terminal.status,'complete', 'The native preparation did not produce a terminal report');
      assert.equal(terminal.record_saved,true);
      const preview = terminal.result.preview;
      assert.equal(preview.manifest_sha256,fixture.manifest_sha256);
      assert.equal(terminal.source_page.attempt_id,fixture.copy_id);
      assert.equal(terminal.source_page.inventory_sha256,fixture.archive_inventory_sha256);
      assert.match(terminal.candidate_snapshot_sha256,/^[a-f0-9]{64}$/);
      if (withFrozenInputs) {
        assert.equal(terminal.candidate_snapshot_sha256,fixture.candidate_snapshot_sha256);
        assert.equal(Boolean(preview.verified_candidate_inputs.history_selected),withHistory);
        assert.equal(preview.verified_candidate_inputs.contacts_selected,withContacts);
        assert.deepEqual(preview.verified_candidate_inputs.documents,frozenDocuments);
      }
      const pending = await api('/api/job-source/pending', {include_last:false});
      assert.equal(pending.active,false);
      assert.equal(pending.cleanup,undefined);
      if (isolated) {
        await page.waitForLoadState('networkidle');
        await page.unrouteAll({behavior:'wait'});
      }
      await page.close();
      await workspace.close();
      workspace = null;
      workspace = await launchWorkspace();
      page = await openPage(workspace,true);
      await openJob();
      const reopened = await verifyReopened(terminal);
      const savedPreview = reopened.result.preview;
      const changed = await verifyChangedEntry(savedPreview);
      const review = savedPreview.views.at(-1);
      let documentHash;
      if (review?.final_summary?.document_image?.scope === 'scrolling_root') {
        const detail = page.locator('.source-copy');
        const select = detail.getByLabel('Saved page view',{exact:true});
        await select.selectOption(String(savedPreview.views.length - 1));
        if (review.final_summary.reading_image) {
          await verifyScreenshot(detail,'View compact copy',review.final_summary.reading_image);
        }
        documentHash = await verifyScreenshot(detail,'View full page',review);
        const status = review.final_review ? 'Summary answers verified' : 'Summary needs review';
        assert(await detail.getByText(status,{exact:true}).isVisible());
      }
      await page.locator('.source-copy').screenshot({path:path.join(root,'reopened-preparation.private.png')});
      if (isolated) {
        assert.equal(isolated.result.starts, 1);
        assert.equal(isolated.result.stops, 0);
        assert(isolated.result.reopenedReads > 0);
        await page.waitForLoadState('networkidle');
        await page.unrouteAll({behavior:'wait'});
        await page.close();
      }
      assert.deepEqual(external,[]);
      assert.deepEqual(errors,[]);
      evidence = {task_id:started.task_id,preparation:before.preparation,terminal:terminal.status,
        ...(changed ? {changed_entry_review:changed} : {}),
        ...(documentHash ? {review_document_sha256:documentHash} : {}),
        saved_source:reopened.source_page,candidate_snapshot_sha256:reopened.candidate_snapshot_sha256,
        workspace_reopened:true,active_history_reloaded:withHistory && !unavailableModel,
        active_contacts_reloaded:withContacts && withFrozenInputs && !unavailableModel,
        active_documents_reloaded:frozenDocuments.length > 0 && !unavailableModel,
        rendered_external_requests:external.length,page_errors:errors.length};
      return evidence;
    }

    // Finish background workspace reads before replacing the document.
    if (renderedStop) await page.waitForLoadState('networkidle');
    await page.reload({waitUntil:'domcontentloaded'});
    await openJob();
    const stop = page.getByRole('button',{name:'Stop preparation',exact:true});
    await stop.waitFor({state:'visible'});
    const after = await status();
    assert.equal(after.status,'running', JSON.stringify(after));
    assert.equal(after.task_id,before.task_id);
    assert.deepEqual(after.preparation,before.preparation);
    const message = await page.locator('.source-copy-status').textContent();
    assert(message.includes(fixture.copy_id) && message.includes(fixture.pdf_name),message);
    await page.locator('.source-copy').screenshot({path:path.join(root,'recovered-active.private.png')});

    let verified, record;
    if (renderedStop) {
      record = attemptRecord(started.task_id);
      const file = 'progress-entries-001.json';
      const deadline = performance.now() + 1100000;
      while (!fs.existsSync(path.join(record,'answers',file))) {
        assert(performance.now() < deadline, 'Missing verified entry');
        await delay(500);
        const running = await status();
        assert.equal(running.status,'running',running.error);
      }
      verified = verifiedCheckpoint(record,file);
      const capture = readOwner(path.join(record,'capture-owner.json'));
      const model = readOwner(path.join(record,'model-session.json'));
      assert.equal(capture.parent_pid, workspace.pid);
      assert.equal(model.parent_pid, capture.pid);
      assert.equal(model.engine, 'Strata');
      assert.equal(model.session_state, 'starting');
      assert(isRunning(model.pid) && isRunning(capture.pid));
    }
    const stopReply = responseFor('/api/job-source/cancel');
    await stop.click();
    const acknowledgement = await stopReply;
    assert.equal(acknowledgement.ok(),true);
    assert.equal(acknowledgement.request().postDataJSON().task_id,started.task_id);
    assert.equal((await acknowledgement.json()).stop_state,'requested');
    let terminal;
    for (let tries = 0; tries < 90; tries++) {
      terminal = await status();
      if (terminal.status !== 'running') break;
      await delay(200);
    }
    assert.equal(terminal.status,'cancelled', JSON.stringify(terminal));
    assert.equal(terminal.record_saved,true);
    assert.equal(terminal.source_page.attempt_id,fixture.copy_id);
    assert.equal(terminal.source_page.inventory_sha256,fixture.archive_inventory_sha256);
    assert.match(terminal.candidate_snapshot_sha256,/^[a-f0-9]{64}$/);
    const pending = await api('/api/job-source/pending', {include_last:false});
    assert.equal(pending.active,false);
    assert.equal(pending.cleanup,undefined);
    await page.waitForFunction(() => document.querySelector('.source-copy-status')?.textContent.includes('Stopped'));
    assert.deepEqual(external,[]);
    if (renderedStop) {
      assert.equal(terminal.retained_preparation.status,'saved');
      await page.waitForLoadState('networkidle');
      await page.unrouteAll({behavior:'wait'});
      await page.close();
      await workspace.close();
      workspace = null;
      workspace = await launchWorkspace();
      page = await openPage(workspace,true);
      await openJob();
      const restored = await status();
      assert.equal(restored.status,'cancelled');
      assert.deepEqual(restored.retained_preparation,terminal.retained_preparation);
      assert.deepEqual(verifiedCheckpoint(record,verified.file),verified);
      assert.equal(sha(fs.readFileSync(path.join(record,'stopped-preparation-manifest.json'))),
        restored.retained_preparation.sha256);
      await page.locator('.source-copy-status').filter({hasText:'Stopped.'}).waitFor();
      await page.locator('#jobs summary').filter({hasText:/^Application records$/}).click();
      const attempt = page.locator('.attempt-entry').filter({hasText:path.basename(record)});
      const historyReply = responseFor('/api/attempts/answers');
      await attempt.getByRole('button',{name:'View answer history',exact:true}).click();
      const history = await (await historyReply).json();
      assert.deepEqual(history.preparation.items,[{entry_index:verified.entry_index,
        label:verified.label, matched_at_capture:true}]);
      const entries = attempt.locator('.answer-history-entry').filter({hasText:'Saved preparation entries'});
      await entries.getByText(/Visual and form checks matched at capture/).waitFor();
      for (const width of [1150,390]) {
        await page.setViewportSize({width,height:844});
        await entries.screenshot({path:path.join(root,'saved-entries-' + width + '.private.png')});
      }
      assert.equal((await api('/api/job-source/pending',{include_last:false})).active,false);
      assert.equal(isolated.result.starts,1);
      assert.equal(isolated.result.stops,1);
      assert(isolated.result.reopenedReads > 0);
      await page.waitForLoadState('networkidle');
      await page.unrouteAll({behavior:'wait'});
      await page.close();
    }
    assert.deepEqual(errors,[]);
    assert.deepEqual(external,[]);
    evidence = {
      ...(renderedStop ? {scope:'isolated rendered workspace',checkpoint_sha256:verified.sha256,
        workspace_reopened:true,history_verified:true} : {}),
      browser:browser.version(), task_id:started.task_id, running_phase:before.phase,
      reopened_phase:after.phase, preparation:after.preparation, stop_requested:true, terminal:terminal.status,
      saved_source:terminal.source_page, candidate_snapshot_sha256:terminal.candidate_snapshot_sha256,
      rendered_external_requests:external.length, page_errors:errors.length, cleanup_pending:false,
    };
    return evidence;
  } finally {
    try {
      if (browser) await browser.close();
    } finally {
      try { if (workspace) await workspace.close(); }
      finally { if (isolated) await isolated.close(); }
    }
  }
}

qualify().then(evidence => {
  evidence.app_closed = true;
  if (renderedStop) {
    assert.equal(backendActivity.length, 2);
    evidence.backend_activity = backendActivity;
  }
  const file = reopenOnly ? 'reopened-verdict.private.json' : 'recovery.private.json';
  fs.writeFileSync(path.join(display,file),JSON.stringify(evidence,null,2));
  console.log(`Compiled preparation ${scenario}: ${evidence.terminal}, workspace exited.`);
}).catch(error => {
  console.error(String(error.stack || error).replace(/#[a-f0-9]{64}/gi,'#[redacted]'));
  process.exitCode = 1;
});
