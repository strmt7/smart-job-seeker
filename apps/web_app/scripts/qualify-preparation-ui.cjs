// Fictional saved-page qualification in the compiled local app. Run in the owned
// job created by tools/qualify_preparation_ui.py.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {spawn} = require('node:child_process');
const {setTimeout: delay} = require('node:timers/promises');

const [root, app, engine, playwright] = process.argv.slice(2);
for (const file of [root, app, engine, playwright]) assert(path.isAbsolute(file));
assert.equal(process.env.WAYPOINT_WORKSPACE_DIR, path.join(root, 'workspace'));
assert.equal(process.env.WAYPOINT_PREPARATION_UI_ROOT, root);
const {chromium} = require(playwright);
const fixture = JSON.parse(fs.readFileSync(path.join(root, 'fixture.private.json'), 'utf8'));
const complete = process.env.WAYPOINT_PREPARATION_UI_CASE === 'complete';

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

async function launchWorkspace() {
  const child = spawn(app, ['--headless'], {windowsHide:true, stdio:['pipe','pipe','pipe']});
  let errorTail = '';
  let output = '';
  const exited = new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('exit', (code, signal) => resolve({code, signal}));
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
  };
  try {
    const url = await within(Promise.race([ready, exited.then(result => {
      throw new Error(`Compiled app exited during startup (${result.code}): ${errorTail}`);
    })]), 30000, 'The compiled app did not open its fictional workspace');
    return {url, close};
  } catch (error) {
    await close();
    throw error;
  }
}

async function qualify() {
  let workspace = await launchWorkspace();
  let browser, evidence;
  const external = [], errors = [];
  try {
    browser = await chromium.launch({
      executablePath:engine, headless:true,
      args:['--disable-background-networking','--disable-component-update',
            '--no-first-run','--no-default-browser-check','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1'],
    });
    const openPage = async ({url}) => {
      const origin = new URL(url).origin;
      const page = await browser.newPage({viewport:{width:1150,height:950}});
      page.on('pageerror', error => errors.push(error.message.replace(/#[a-f0-9]{64}/g,'#[redacted]')));
      await page.route('**/*', route => {
        const request = route.request();
        if (new URL(request.url()).origin === origin) return route.continue();
        external.push(request.resourceType());
        return route.abort();
      });
      await page.goto(url, {waitUntil:'domcontentloaded'});
      return page;
    };
    let page = await openPage(workspace);
    const api = (route, data) => page.evaluate(async ({route,data,token}) => {
      const response = await fetch(route, {
        method:'POST',
        headers:{'Content-Type':'application/json','X-Workspace-Token':token},
        body:JSON.stringify(data),
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body.error || 'Local workspace request failed');
      return body;
    }, {route,data,token:new URL(workspace.url).hash.slice(1)});
    const openJob = async () => {
      await page.getByRole('heading',{name:'Fictional preparation role',level:2,exact:true}).waitFor();
      await page.getByText('Details and records',{exact:true}).click();
    };
    const responseFor = endpoint => page.waitForResponse(response =>
      response.request().method() === 'POST' && new URL(response.url()).pathname === endpoint);

    await openJob();
    await page.getByText('Prepare application',{exact:true}).click();
    if (complete) await page.getByLabel('Use saved contact details',{exact:true}).check();
    await page.getByText('Candidate PDFs',{exact:true}).click();
    await page.getByRole('button',{name:'Add PDF',exact:true}).click();
    await page.getByRole('combobox',{name:'Selected PDF',exact:true}).selectOption(fixture.pdf_id);
    await page.getByRole('button',{name:'Find saved visual check',exact:true}).click();
    await page.getByRole('combobox',{name:'Saved visual check',exact:true}).selectOption(fixture.check_id);
    const startReply = responseFor('/api/job-source/preview-start');
    await page.getByRole('button',{name:'Prepare offline for review',exact:true}).click();
    const started = await (await startReply).json();
    assert.match(started.task_id, /^[a-f0-9]{32}$/, JSON.stringify(started));
    fs.writeFileSync(path.join(root,'started.private.json'),JSON.stringify({task_id:started.task_id}));
    const status = () => api('/api/job-source/status', {task_id:started.task_id});
    let before;
    for (let tries = 0; tries < 100; tries++) {
      before = await status();
      assert.equal(before.status, 'running', JSON.stringify(before));
      if (before.phase === 'rehearsal') break;
      await delay(150);
    }
    assert.equal(before.phase,'rehearsal');
    assert.equal(before.preparation.source_attempt_id,fixture.copy_id);
    assert.equal(before.preparation.saved_contacts,complete);
    assert.deepEqual(before.preparation.documents,[{
      document_id:fixture.pdf_id,role:'cv',visual_attempt:fixture.check_id,
    }]);

    if (complete) {
      const end = Date.now() + 1650000;
      let terminal = before;
      while (terminal.status === 'running' && Date.now() < end) {
        await delay(1250);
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
      const pending = await api('/api/job-source/pending', {include_last:false});
      assert.equal(pending.active,false);
      assert.equal(pending.cleanup,undefined);
      await page.close();
      await workspace.close();
      workspace = null;
      workspace = await launchWorkspace();
      page = await openPage(workspace);
      await openJob();
      const reopened = await api('/api/job-source/status', {job_id:fixture.job_id});
      assert.equal(reopened.attempt_id,terminal.attempt_id);
      assert.equal(reopened.status,'complete');
      assert.deepEqual(reopened.source_page,terminal.source_page);
      assert.equal(reopened.candidate_snapshot_sha256,terminal.candidate_snapshot_sha256);
      assert.deepEqual(reopened.result.preview.verified_candidate_inputs,preview.verified_candidate_inputs);
      assert.deepEqual(reopened.result.preview.views,preview.views);
      await page.locator('.source-copy').screenshot({path:path.join(root,'reopened-preparation.private.png')});
      assert.deepEqual(external,[]);
      assert.deepEqual(errors,[]);
      evidence = {task_id:started.task_id,preparation:before.preparation,terminal:terminal.status,
        saved_source:reopened.source_page,candidate_snapshot_sha256:reopened.candidate_snapshot_sha256,
        workspace_reopened:true,rendered_external_requests:external.length,page_errors:errors.length};
      return evidence;
    }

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
    assert.deepEqual(errors,[]);
    evidence = {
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
      if (workspace) await workspace.close();
    }
  }
}

qualify().then(evidence => {
  evidence.app_closed = true;
  fs.writeFileSync(path.join(root,'recovery.private.json'),JSON.stringify(evidence,null,2));
  console.log(complete ? 'Compiled preparation recorded, reopened, and exited.' :
    'Compiled preparation recovered, stopped, recorded, and exited.');
}).catch(error => {
  console.error(String(error.stack || error).replace(/#[a-f0-9]{64}/gi,'#[redacted]'));
  process.exitCode = 1;
});
