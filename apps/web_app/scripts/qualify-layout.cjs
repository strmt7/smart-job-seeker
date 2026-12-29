// Development-only qualification. All browsers are headless and profiles are disposable.
const { spawn } = require('node:child_process'),
  fs = require('node:fs'),
  path = require('node:path');
const { parseArgs } = require('node:util'),
  { setTimeout: delay } = require('node:timers/promises'),
  os = require('node:os'),
  crypto = require('node:crypto');
const { values: options } = parseArgs({
  options: {
    quick: { type: 'boolean' },
    'geometry-only': { type: 'boolean' },
    'source-assets': { type: 'boolean' },
    browser: { type: 'string' },
    executable: { type: 'string' },
    help: { type: 'boolean' },
  },
});
if (options.help) {
  console.log(
    'Headless layout qualification using fictional data and actual browser zoom.\nOptions: --quick --geometry-only --source-assets --browser <Chromium exe> --executable <app exe>\nInstall dev dependency: npm install --prefix target/layout-qa --no-save --ignore-scripts playwright-core@1.65.0',
  );
  process.exit(0);
}
if(process.platform==='win32' && process.env.WAYPOINT_LAYOUT_CONTAINED!=='1')throw Error('Run python -B tools/qualify_layout.py so all layout processes are owned and bounded');
const browserZoom = !options['geometry-only'];
const repo = path.resolve(__dirname, '../../..');
const { chromium } = require(path.join(repo, 'target/layout-qa/node_modules/playwright-core'));
if (os.freemem() < Math.min(6 * 1024 ** 3, Math.max(2 * 1024 ** 3, os.totalmem() * 0.15)))
  throw Error('Not enough available RAM for layout qualification');
const browserExecutable =
  options.browser || 'C:/Program Files/Google/Chrome/Application/chrome.exe';
const executable = options.executable || path.join(repo, 'target/debug/waypoint_web.exe');
if (!fs.existsSync(executable) || !fs.existsSync(browserExecutable))
  throw Error('Build the app and select an installed Chromium executable first');
const root = repo,
  scratch = fs.mkdtempSync(path.join(root, 'target', 'layout-matrix-'));
const child = spawn(executable, ['--headless'], {
  env: {
    ...process.env,
    APPDATA: path.join(scratch, 'appdata'),
    WAYPOINT_WORKSPACE_DIR: path.join(scratch, 'workspace'),
    WAYPOINT_NO_BROWSER: '1',
    WAYPOINT_NO_TRAY: '1',
  },
  windowsHide: true,
  stdio: ['pipe', 'pipe', 'pipe'],
});
process.once('exit', () => child.kill());
fs.writeFileSync(
  path.join(scratch, 'process-owner.json'),
  JSON.stringify({
    appPid: child.pid,
    controllerPid: process.pid,
    executable: path.resolve(executable),
    startedAt: Date.now(),
  }),
);
console.log('Layout evidence: '+scratch);
let context, browser, page, build=null, phase='startup';
const errors=[],failures=[],cases=[],keyboardSplits=[],accessibilityChecks=[];
/**
 * Selects enabled, exposed and focusable controls from a Chromium accessibility tree.
 * @param {object[]} nodes Native accessibility tree nodes.
 * @returns {{controls: number, unnamed: string[]}} Control count and roles lacking names.
 */
function accessibleControlNames(nodes) {
  const roles = new Set(['button','textbox','searchbox','combobox','checkbox','radio','link',
    'spinbutton','slider','switch','menuitem','tab','separator','DisclosureTriangle']);
  const controls = nodes.filter(node => !node.ignored && roles.has(node.role?.value)
    && node.properties?.some(property => property.name === 'focusable' && property.value?.value === true)
    && !node.properties?.some(property => property.name === 'disabled' && property.value?.value === true));
  return {
    controls: controls.length,
    unnamed: controls.filter(node => !String(node.name?.value ?? '').trim()).map(node => node.role.value),
  };
}

/**
 * Checks accessible names in a representative rendered workspace state.
 * @param {string} label Exact viewport and view case label.
 * @returns {Promise<void>} Records semantic control observations alongside layout evidence.
 */
async function auditAccessibleNames(label) {
  const session = await bounded(context.newCDPSession(page), label + ' accessibility session');
  try {
    const {nodes} = await bounded(session.send('Accessibility.getFullAXTree'), label + ' accessibility tree');
    const result = accessibleControlNames(nodes);
    accessibilityChecks.push({label, ...result});
    if (!result.controls || result.unnamed.length) failures.push({label, accessibilityNames: result});
  } finally {
    await bounded(session.detach(), label + ' accessibility session cleanup');
  }
}

async function visibleBox(locator,label){
  phase=label;
  await bounded(locator.waitFor({state:'visible',timeout:10000}),label+' visibility',11000);
  await bounded(locator.scrollIntoViewIfNeeded({timeout:10000}),label+' stability',11000);
  const box=await locator.boundingBox();
  if(!box||!['x','y','width','height'].every(key=>Number.isFinite(box[key]))||box.width<=0||box.height<=0)throw Error(label+' has no usable visible geometry');
  return box;
}

async function bounded(operation, label, milliseconds = 15000) {
  let timer;
  try {
    return await Promise.race([
      operation,
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error(label + ' timed out')), milliseconds);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}
/**
 * Exercises both selection groups without starting a draft or contacting a listing.
 * @param {import('playwright-core').Page} page Isolated fictional workspace.
 * @returns {Promise<void>} Restores the active list with no selections.
 */
async function checkJobLists(page) {
  const assert = require('node:assert/strict');
  const list = page.locator('#job-visibility-filter');
  const selection = page.locator('.bulk-actions > summary');
  const total = page.locator('#selection-total');
  const filter = page.locator('#filter');
  const jobs = page.locator('#jobs .job-title');
  await page.locator('#jobs .job-select input').first().check();
  assert.equal(await total.textContent(), '1');
  await list.selectOption('shortlist');
  assert.equal(await jobs.count(), 1);
  await page.locator('#jobs .job-review-select input').check();
  assert.equal(await total.textContent(), '2');
  const menu = page.locator('#quick-view summary');
  await menu.click();
  await page.locator('#quick-view [data-list-view][aria-pressed="false"]').first().click();
  assert.equal(await list.inputValue(), 'shortlist');
  assert.equal(await total.textContent(), '2');
  assert.equal(await jobs.count(), 1);
  await menu.click();
  await page.locator('#quick-undo').click();
  assert.equal(await page.locator('#jobs .job-review-select input').isChecked(), true);
  await selection.click();
  assert.match(await page.locator('#outside-selection').innerText(), /1 selected job is outside/);
  assert.equal(await page.locator('#select-visible').isDisabled(), true);
  await page.locator('#clear-review-selection').click();
  assert.equal(await total.textContent(), '1');
  await selection.click();
  await filter.fill('fictional-no-such-title');
  assert.equal(await jobs.count(), 0);
  await page.getByRole('button', { name: 'Clear search and filters', exact: true }).click();
  assert.equal(await list.inputValue(), 'shortlist');
  assert.equal(await jobs.count(), 1);
  assert.equal(await filter.evaluate(el => document.activeElement === el), true);
  await list.selectOption('active');
  assert.equal(await jobs.count(), 3);
  assert.equal(await page.locator('#jobs .job-select input:checked').count(), 1);
  await selection.click();
  assert.equal(await page.locator('#outside-selection').isVisible(), false);
  await page.locator('#clear-selection').click();
  assert.equal(await total.textContent(), '');
  await selection.click();
}

async function checkSavedEmailDownload(address) {
  const url = new URL(address);
  const headers = {'Content-Type': 'application/json', 'X-Workspace-Token': url.hash.slice(1)};
  const startup = AbortSignal.timeout(30000);
  for (;;) {
    const response = await fetch(new URL('/api/workspace/status', url.origin), {
      headers, redirect: 'error', signal: startup,
    });
    if (!response.ok) throw Error(`The workspace health check returned HTTP ${response.status}`);
    const {status} = await response.json();
    if (status === 'ready') break;
    if (status !== 'opening') throw Error('The fictional workspace could not open');
    await delay(50, undefined, {signal: startup});
  }
  const request = async (route, value) => {
    const response = await fetch(new URL(route, url.origin), {
      method: 'POST',
      headers,
      body: JSON.stringify(value),
      redirect: 'error',
      signal: AbortSignal.timeout(12000),
    });
    if (!response.ok) throw Error(`The ${route} check returned HTTP ${response.status}`);
    return response;
  };
  const saved = await request('/api/jobs/add', {
    url: 'https://email-layout.fixture.invalid/role',
    title: 'Fictional archival engineer',
    employer: 'Fictional layout qualification',
  });
  const {id} = await saved.json();
  await (await request('/api/shortlist', {id})).json();
  const draft = await request('/api/email-draft', {
    id, recipient: 'hiring@example.invalid', subject: 'Fictional résumé',
    message: 'A fictional draft kept in the application archive.', documents: [],
  });
  const original = Buffer.from(await draft.arrayBuffer());
  if (!original.length) throw Error('The fictional draft is empty');
  const history = await (await request('/api/attempts/list', {id})).json();
  const attempt = history.attempts.find(record => record.status === 'email_draft_saved');
  if (!attempt || !/^[a-f0-9]{32}$/.test(attempt.attempt_id)) throw Error('The draft is missing from history');
  const input = {id, attempt_id: attempt.attempt_id};
  const review = await (await request('/api/attempts/review-summary', input)).json();
  if (review.email_packet?.status !== 'verified' || review.email_packet.files !== 3)
    throw Error('The saved email packet could not be verified');
  const read = await request('/api/attempts/email-draft', input);
  if (read.headers.get('cache-control') !== 'no-store' ||
      !Buffer.from(await read.arrayBuffer()).equals(original))
    throw Error('The saved email download did not return the exact message');
  return {verifiedFiles: review.email_packet.files, mimeBytes: original.length};
}

(async () => {
  let completed=false,fatal=null,savedEmail=null;
  try {
    const address = await new Promise((resolve, reject) => {
      let out = '';
      const cleanup = () => {
        clearTimeout(timer);
        child.stdout.off('data', onData);
        child.off('exit', onExit);
        child.off('error', onError);
        child.stdout.resume();
      };
      const onExit = () => { cleanup(); reject(Error('server exited')); };
      const onError = error => { cleanup(); reject(error); };
      const timer = setTimeout(() => { cleanup(); reject(Error('startup timeout')); }, 30000);
      const onData = buffer => {
        out += buffer;
        if (out.length > 65536) {
          cleanup();
          reject(Error('startup output exceeded its budget'));
          return;
        }
        const match = out.match(/http:\/\/127\.0\.0\.1:\d+\/#([a-f0-9]{64})/);
        if (match) {
          cleanup();
          resolve(match[0]);
        }
      };
      child.stdout.on('data', onData);
      child.stderr.resume();
      child.once('exit', onExit);
      child.once('error', onError);
    });
    if (!options['source-assets']) {
      phase = 'saved-email-download';
      savedEmail = await checkSavedEmailDownload(address);
    }
    const origin = new URL(address).origin,
      extensionPath = path.join(scratch, 'extension'),
      profile = path.join(scratch, 'browser');
    if (browserZoom) {
      fs.mkdirSync(extensionPath);
      fs.writeFileSync(
        path.join(extensionPath, 'manifest.json'),
        JSON.stringify({
          manifest_version: 3,
          name: 'Smart Jobseeker layout qualification',
          version: '1.0',
          permissions: ['tabs'],
        }),
      );
      fs.writeFileSync(
        path.join(extensionPath, 'control.html'),
        '<!doctype html><title>Layout test controller</title>',
      );
    }
    context = await chromium.launchPersistentContext(profile, {
      viewport: { width: 1440, height: 900 },
      executablePath: browserExecutable,
      headless: true,
      args: browserZoom ? ['--enable-automation', '--enable-unsafe-extension-debugging'] : ['--enable-automation'],
      ignoreDefaultArgs: browserZoom ? ['--disable-extensions'] : [],
    });
    browser = context.browser();
    const cdp = await browser.newBrowserCDPSession();
    const { arguments: browserArgs } = await cdp.send('Browser.getBrowserCommandLine');
    if (!browserArgs.includes('--remote-debugging-pipe') ||
        browserArgs.some(arg => arg.startsWith('--remote-debugging-port')))
      throw Error('Layout qualification requires pipe-only browser debugging');
    const extension = browserZoom
      ? await cdp.send('Extensions.loadUnpacked', { path: extensionPath }) : null;
    page = await context.newPage();
    page.on('pageerror', (error) => errors.push(error.message));
    const pdf = {
      id: 'fictional-pdf',
      name: 'Fictional engineering CV with a deliberately long document filename.pdf',
      size: 24000,
    };
    const jobs = [
      [
        'Senior Research Engineer — Applied Systems and Platform Reliability',
        'Fictional Centre for Applied Engineering and Environmental Research',
      ],
      ['Product Designer', 'Riverbend Studio'],
      ['Operations Coordinator', 'Northstar Labs'],
    ].map(([title, employer], i) => ({
      job: {
        id: 'fictional-' + i,
        title,
        employer,
        location: 'Berlin · Hybrid',
        state: i === 1 ? 'shortlisted' : 'discovered',
        source: 'Fictional layout fixture',
        posted_at: ['2026-03-22T23:59:59-05:00', 'unix:1774224000000', 'invalid'][i],
        first_seen: i === 0 ? '1774224000' : null,
        last_seen: i === 1 ? '1774224000' : 'invalid',
      },
      remote_status: i === 0 ? false : null,
      score: 0,
      excluded_reasons: [],
      unknown_constraints: [],
    }));
    const png = fs
      .readFileSync(path.join(root, 'apps/web_app/tests/fictional-styled-document.png'))
      .toString('base64');
    const previewTasks = new Map();
    const previewSource = crypto.createHash('sha256').update('fictional layout PDF source').digest('hex');
    await context.route('**/*', async (route) => {
      try {
        const u = new URL(route.request().url());
        if (u.protocol === 'chrome-extension:') return route.continue();
        if (u.origin !== origin) return route.abort();
        if (u.pathname === '/api/state') {
          const routeOptions = options['source-assets'] ? {url: new URL('/api/state', u.origin).toString()} : {};
          const response = await route.fetch(routeOptions),
            data = await response.json();
          if (Array.isArray(data.evidence_lists)) {
            data.evidence_lists = [[]];
            data.jobs = jobs.map(job => ({...job, matched: 0, unknown_constraints: 0, excluded_reasons: 0}));
          } else {
            data.jobs = jobs;
          }
          data.documents = [
            pdf,
            { id: 'fictional-docx', name: 'Fictional cover letter.docx', size: 17000 },
          ];
          data.profile = { ...data.profile, cv_template_id: pdf.id,
            career_history: JSON.stringify({version:1,employment:[{id:'a'.repeat(32),employer:'Fictional Centre for Applied Engineering and Environmental Research',title:'Systems engineer with a deliberately long title for layout qualification',location:'Fictional City',start_date:'2020',end_date:'',current:true,description:'Built fictional systems. '.repeat(8),reviewed:true}],education:[{id:'b'.repeat(32),institution:'Fictional University',qualification:'MSc',start_date:'2014',end_date:'2018',reviewed:false}]}) };
          return route.fulfill({ response, json: data });
        }
        if (u.pathname === '/api/documents/preview-start') {
          const body = route.request().postDataJSON();
          if (body.id !== pdf.id || body.page !== 0)
            throw Error('Layout fixture received another PDF or page');
          if (body.request_id === undefined)
            return route.fulfill({ json: { task_id: 'fictional-preview' } });
          if (!/^b-[0-9a-f]{32}$/.test(body.request_id))
            throw Error('Layout fixture received an invalid preview request');
          const task = 'pdf-preview-' + body.request_id;
          const receipt = { task_id: task, document_id: pdf.id, page_index: 0, source_sha256: previewSource };
          previewTasks.set(task, receipt);
          return route.fulfill({ json: receipt });
        }
        if (u.pathname === '/api/listing-description') {
          const { id } = route.request().postDataJSON();
          return route.fulfill({ json: { job_id: id, description: 'Fictional duties for the saved role.', truncated: false } });
        }
        if (u.pathname === '/api/documents/preview-status') {
          const body = route.request().postDataJSON();
          const receipt = previewTasks.get(body.task_id);
          if (receipt && (body.document_id !== receipt.document_id || body.page !== receipt.page_index))
            throw Error('Layout fixture received a mismatched preview status');
          if (!receipt && body.task_id !== 'fictional-preview')
            throw Error('Layout fixture received an unknown preview task');
          return route.fulfill({
            json: { ...receipt, status: 'complete', page: { page: 0, pages: 1, image: png } },
          });
        }
        const file = u.pathname === '/' ? 'index.html' : u.pathname.slice(1);
        if (
          options['source-assets'] &&
          ['index.html', 'app.js', 'layout.js', 'review-list.js', 'preparation.js', 'workspace-navigation.js', 'candidate-history.js', 'history-mapping.js', 'style.css', 'workspace-theme.css'].includes(file)
        )
          return route.fulfill({
            path: path.join(root, 'apps/web_app/web', file),
            contentType: file.endsWith('.css')
              ? 'text/css'
              : file.endsWith('.js')
                ? 'text/javascript'
                : 'text/html',
          });
        return route.continue();
      } catch (error) {
        errors.push('Request interception failed: ' + error.message);
        await route.abort().catch(() => {});
      }
    });
    await page.goto(address, { waitUntil: 'networkidle' });
    if ((await page.title()) !== 'Smart Jobseeker') throw Error('Unexpected application title');
    const controller = extension ? await context.newPage() : null;
    if (controller) await controller.goto('chrome-extension://' + extension.id + '/control.html');
    await page.bringToFront();
    phase = 'saved-job-lists';
    await checkJobLists(page);
    await page.locator('#open-job-search').click();
    if (
      !(await page
        .locator('#web-search input[name="query"]')
        .evaluate((el) => document.activeElement === el))
    )
      throw Error('Find jobs did not open the wider-web search');
    await page.locator('#web-search input[name="query"]').evaluate((el) => {
      for (let parent = el.parentElement; parent; parent = parent.parentElement)
        if (parent.tagName === 'DETAILS') parent.open = false;
    });

    async function zoom(factor) {
      if (!controller) {
        if (factor !== 1) throw Error('A browser zoom case requires the zoom controller');
        return;
      }
      const actual = await bounded(
        controller.evaluate(
          async ({ origin, factor }) => {
            const [tab] = await chrome.tabs.query({ url: origin + '/*' });
            if (!tab) throw Error('Application tab missing');
            await chrome.tabs.setZoomSettings(tab.id, { mode: 'automatic', scope: 'per-tab' });
            await chrome.tabs.setZoom(tab.id, factor);
            return chrome.tabs.getZoom(tab.id);
          },
          { origin, factor },
        ),
        'Browser zoom',
      );
      if (Math.abs(actual - factor) > 0.01) throw Error('Browser zoom did not apply');
      // The extension can report the new zoom before the application viewport reflows.
      const expectedWidth = page.viewportSize().width / actual;
      await page.waitForFunction(expected => Math.abs(innerWidth - expected) <= 1,
        expectedWidth, {timeout: 5000});
    }
    async function settle() {
      await bounded(
        page.evaluate(
          () =>
            new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
        ),
        'Headless layout settling',
        5000,
      );
    }
    async function audit(label, headingSelector = null) {
      phase=label;
      await settle();
      const result = await page.evaluate((headingSelector) => {
        const dialog = document.querySelector('dialog[open]'),
          box = dialog?.getBoundingClientRect();
        const view = document.querySelector('aside').dataset.view;
        const section = {
          job: '#selected-job',
          profile: '#profile-section',
          documents: '#documents-section',
          settings: '#settings-section',
          applications: '#applications-section',
        }[view];
        const heading = document.querySelector(headingSelector || section + '>h2')?.getBoundingClientRect();
        const tabs = document
          .querySelector('nav[aria-label="Workspace sections"]')
          .getBoundingClientRect();
        // A word can break inside the pane without causing horizontal overflow.
        const title = document.querySelector('#jobs-title');
        const range = document.createRange();
        range.selectNodeContents(title);
        const titleLines = new Set([...range.getClientRects()].map(rect => Math.round(rect.top)));
        const jobTitleClipped = titleLines.size > 1 || title.scrollWidth > title.clientWidth + 1;
        const headingClipped =
          !dialog &&
          innerWidth > 850 &&
          heading &&
          heading.bottom > tabs.top &&
          heading.top < tabs.bottom - 1;

        return {
          width: innerWidth,
          height: innerHeight,
          ratio: devicePixelRatio,
          overflow: document.documentElement.scrollWidth > innerWidth + 1,
          historyOverflow: view === 'profile' && (()=>{const history=document.querySelector('#candidate-history');return Boolean(history&&history.scrollWidth>history.clientWidth+1);})(),
          headingClipped: Boolean(headingClipped),
          jobTitleClipped,
          dialogOutside: Boolean(
            box &&
            (box.x < -1 ||
              box.y < -1 ||
              box.right > innerWidth + 1 ||
              box.bottom > innerHeight + 1),
          ),
          offenders: [...document.querySelectorAll('body *')]
            .filter((el) => {
              const box = el.getBoundingClientRect();
              return (
                box.width > 0 &&
                box.height > 0 &&
                box.right > innerWidth + 2 &&
                getComputedStyle(el).position !== 'absolute'
              );
            })
            .slice(0, 8)
            .map((el) => ({
              tag: el.tagName,
              id: el.id,
              className: typeof el.className === 'string' ? el.className : '',
              right: Math.round(el.getBoundingClientRect().right),
            })),
        };
      }, headingSelector);
      cases.push({ label, ...result });
      fs.writeFileSync(
        path.join(scratch, 'progress.json'),
        JSON.stringify({ cases: cases.length, latest: label }),
      );
      if (result.overflow || result.historyOverflow || result.dialogOutside || result.headingClipped || result.jobTitleClipped)
        failures.push({ label, ...result });
      return result;
    }
    for (const [width, height] of [
      [320, 568],
      [390, 844],
      [568, 320],
      [768, 1024],
      [850, 600],
      [851, 600],
      [1024, 768],
      [1280, 960],
      [1440, 900],
      [1920, 1080],
      [2560, 1440],
      [3840, 2160],
    ]) {
      await page.setViewportSize({ width, height });
      for (const factor of browserZoom ? [0.8, 1, 1.25, 1.5, 2, 4] : [1]) {
        if (width / factor < 319 || height / factor < 239 || options.quick) continue;
        await zoom(factor);
        for (const view of ['job', 'profile', 'documents', 'settings', 'applications']) {
          await page.evaluate((view) => {
            setWorkspaceView(view);
            document.querySelector('#profile-editor').open = true;
          }, view);
          await audit(`${width}x${height}@${factor}:${view}`);
          if ((width === 320 || width === 1280) && factor === 1)
            await auditAccessibleNames(`${width}x${height}@${factor}:${view}`);
          if (
            view === 'settings' &&
            ((width === 3840 && factor === 1) || (width === 1280 && factor === 4))
          ) {
            await page.screenshot({
              path: path.join(scratch, `settings-${width}-zoom-${factor}.png`),
            });
          }
        }
        await page.locator('#open-license').click();
        await audit(`${width}x${height}@${factor}:license`);
        await page.locator('#close-license').click();
      }
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    await zoom(1);
    await page.bringToFront();
    await page.evaluate(() => setWorkspaceView('documents'));
    await settle();
    async function checkKeyboardSplit(handle, paneSelector, setting, label) {
      phase = `keyboard divider: ${setting}`;
      const read = () => handle.evaluate((node, selector) => ({
        value: Number(node.getAttribute('aria-valuenow')),
        min: Number(node.getAttribute('aria-valuemin')),
        max: Number(node.getAttribute('aria-valuemax')),
        controlled: document.getElementById(node.getAttribute('aria-controls')) === document.querySelector(selector),
        width: document.querySelector(selector).getBoundingClientRect().width,
        tabIndex: node.tabIndex,
        focused: document.activeElement === node,
      }), paneSelector);
      await handle.waitFor({state: 'visible', timeout: 5000});
      await handle.focus();
      await settle();
      const initial = await read();
      if (!initial.controlled || !initial.focused || initial.tabIndex !== 0 || !(initial.min > 0 && initial.max > initial.min))
        throw Error(`${label} has no focused keyboard range or controlled pane: ${JSON.stringify(initial)}`);
      await handle.press('Home');
      await settle();
      const smallest = await read();
      if (smallest.value !== smallest.min || !smallest.focused)
        throw Error(`${label} did not reach its keyboard minimum: ${JSON.stringify({initial, smallest})}`);
      await handle.press('ArrowRight');
      await settle();
      const wider = await read();
      if (wider.width <= smallest.width || wider.value <= smallest.value || !wider.focused)
        throw Error(`${label} did not grow from the keyboard`);
      await handle.press('End');
      await settle();
      const largest = await read();
      if (largest.value !== largest.max || !largest.focused)
        throw Error(`${label} did not reach its keyboard maximum: ${JSON.stringify({wider, largest})}`);
      await handle.press('ArrowLeft');
      await settle();
      const narrower = await read();
      if (narrower.width >= largest.width || narrower.value >= largest.value || !narrower.focused)
        throw Error(`${label} did not shrink from the keyboard`);
      const saved = await page.evaluate(key => JSON.parse(sessionStorage.getItem('smart-jobseeker-layout-v1'))?.[key], setting);
      if (!Number.isFinite(saved) || Math.abs(100 * saved - narrower.value) > 0.1)
        throw Error(`${label} did not save its keyboard position`);
      await handle.dblclick();
      await settle();
      keyboardSplits.push(setting);
    }
    const divider = page.locator('main>.resize-divider');
    await checkKeyboardSplit(divider, '#jobs-pane', 'jobs', 'Jobs and workspace divider');
    let box = await visibleBox(divider,'Main divider');
    await page.mouse.move(box.x + box.width / 2, box.y + 150);
    await page.mouse.down();
    await page.mouse.move(80, box.y + 150, { steps: 12 });
    await page.mouse.up();
    await settle();
    if ((await page.locator('#jobs-pane').evaluate((el) => el.getBoundingClientRect().width)) < 279)
      throw Error('Jobs pane escaped minimum');
    box = await visibleBox(divider,'Main divider');
    await page.mouse.move(box.x + box.width / 2, box.y + 150);
    await page.mouse.down();
    await page.mouse.move(3000, box.y + 150, { steps: 12 });
    await page.mouse.up();
    await settle();
    if (
      (await page.locator('#workspace-pane').evaluate((el) => el.getBoundingClientRect().width)) <
      419
    )
      throw Error('Workspace escaped minimum');
    const savedWidth = await page
      .locator('#jobs-pane')
      .evaluate((el) => el.getBoundingClientRect().width);
    await page.reload({ waitUntil: 'networkidle' });
    await settle();
    if (
      Math.abs(
        (await page.locator('#jobs-pane').evaluate((el) => el.getBoundingClientRect().width)) -
          savedWidth,
      ) > 2
    )
      throw Error('Pane size was not retained on reload');
    await page.evaluate(() => setWorkspaceView('documents'));
    await divider.dblclick();
    await settle();
    await audit('main-divider-drag-bounds-and-reset');
    box = await visibleBox(divider,'Main divider');
    await page.mouse.move(box.x + 5, box.y + 100);
    await page.mouse.down();
    await page.setViewportSize({ width: 600, height: 800 });
    await settle();
    if (await page.evaluate(() => document.documentElement.hasAttribute('data-pane-drag')))
      throw Error('Viewport change left a stale drag state');
    await page.mouse.up();
    await page.setViewportSize({ width: 1440, height: 900 });
    await settle();
    await audit('viewport-change-during-drag');
    const libraryDivider = page.locator('.document-layout>.resize-divider');
    if (await libraryDivider.isVisible()) {
      await checkKeyboardSplit(libraryDivider, '.document-library', 'library', 'Document library divider');
      const b = await visibleBox(libraryDivider.locator('span'),'Library resize grip'),
        before = await page
          .locator('.document-library')
          .evaluate((el) => el.getBoundingClientRect().width);
      await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
      await page.mouse.down();
      await page.mouse.move(b.x + b.width / 2 + 80, b.y + b.height / 2, { steps: 10 });
      await page.mouse.up();
      await settle();
      if (
        Math.abs(
          (await page
            .locator('.document-library')
            .evaluate((el) => el.getBoundingClientRect().width)) - before,
        ) < 30
      )
        throw Error('Library divider did not resize');
    }
    await page.evaluate(
      (doc) =>
        showDocument({
          ...doc,
          text: 'Fictional Candidate\nEngineering experience\nProject coordination\nCommunication and documentation',
          coverage: { pages: 1, pages_without_selectable_text: [] },
        }),
      pdf,
    );
    await page.evaluate((doc) => previewPdf(doc), pdf);
    await settle();
    const reviewDivider = page.locator('.document-review-panes>.resize-divider');
    if (!(await reviewDivider.isVisible())) throw Error('Paired review divider missing');
    await checkKeyboardSplit(reviewDivider, '#pdf-preview', 'review', 'Paired document review divider');
    let r = await visibleBox(reviewDivider.locator('span'),'PDF/text resize grip');
    const beforeReview = await page
      .locator('#pdf-preview')
      .evaluate((el) => el.getBoundingClientRect().width);
    await page.mouse.move(r.x + r.width / 2, r.y + r.height / 2);
    await page.mouse.down();
    await page.mouse.move(r.x + r.width / 2 + 80, r.y + r.height / 2, { steps: 10 });
    await page.mouse.up();
    await settle();
    if (
      Math.abs(
        (await page.locator('#pdf-preview').evaluate((el) => el.getBoundingClientRect().width)) -
          beforeReview,
      ) < 30
    )
      throw Error('PDF/text divider did not resize');
    const picture = page.locator('.pdf-page-frame');
    await picture.scrollIntoViewIfNeeded();
    r = await visibleBox(picture,'PDF page frame');
    await page.mouse.move(r.x + r.width - 4, r.y + r.height - 4);
    await page.mouse.down();
    await page.mouse.move(r.x + r.width - 4, r.y + r.height - 94, { steps: 10 });
    await page.mouse.up();
    await settle();
    if ((await visibleBox(picture,'PDF page frame')).height > r.height - 40)
      throw Error('PDF page frame did not resize');
    const extracted = page.locator(
      '#document-preview textarea[aria-label="Extracted document text"]',
    );
    await extracted.scrollIntoViewIfNeeded();
    r = await visibleBox(extracted,'Extracted text area');
    await page.mouse.move(r.x + r.width - 4, r.y + r.height - 4);
    await page.mouse.down();
    await page.mouse.move(r.x + r.width - 4, r.y + r.height + 76, { steps: 10 });
    await page.mouse.up();
    await settle();
    if ((await visibleBox(extracted,'Extracted text area')).height < r.height + 30)
      throw Error('Extracted text area did not resize');
    await page.screenshot({ path: path.join(scratch, 'documents-desktop.png') });
    await audit('paired-pdf-text-review');
    await page.locator('#open-license').click();
    const dialog = page.locator('#license-dialog');
    let d = await visibleBox(dialog,'License dialog');
    await page.mouse.move(d.x + d.width - 4, d.y + d.height - 4);
    await page.mouse.down();
    await page.mouse.move(d.x + d.width - 324, d.y + d.height - 154, { steps: 15 });
    await page.mouse.up();
    await settle();
    const resized = await visibleBox(dialog,'License dialog');
    if (resized.width > d.width - 100) throw Error('License dialog did not resize');
    await audit('resized-license-dialog');
    await page.screenshot({ path: path.join(scratch, 'resized-license.png') });
    await page.locator('#close-license').click();
    for (const [width, height, factor] of [
      [1280, 960, 4],
      [1440, 900, 2],
      [1024, 768, 1],
      [768, 1024, 1],
      [390, 844, 1],
      [2560, 1440, 1.25],
    ]) {
      if (!browserZoom && factor !== 1) continue;
      await page.setViewportSize({ width, height });
      await zoom(factor);
      await audit('paired-review-' + width + '@' + factor);
      const staleSplitOverflows = await page.evaluate(() => {
        if (innerWidth > 850) return false;
        const main = document.querySelector('main'), split = main.classList.contains('resizable-split');
        const prior = main.style.getPropertyValue('--split-columns');
        main.classList.add('resizable-split');
        main.style.setProperty('--split-columns', '1000px 10px minmax(0, 1fr)');
        try {
          return document.documentElement.scrollWidth > innerWidth + 1 ||
            getComputedStyle(main.querySelector('.resize-divider')).display !== 'none';
        } finally {
          main.classList.toggle('resizable-split', split);
          if (prior) main.style.setProperty('--split-columns', prior);
          else main.style.removeProperty('--split-columns');
        }
      });
      if (staleSplitOverflows) throw Error('A previous desktop split overflows the narrow viewport before resize processing');
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    await zoom(1);
    await page.evaluate(() => setWorkspaceView('settings'));
    await settle();
    if (
      (await page
        .locator('.settings-nav a[href="#settings-interface"]')
        .getAttribute('aria-current')) !== 'location'
    )
      throw Error('Default settings location marker is incorrect');
    for (const hash of [
      '#settings-interface',
      '#settings-list',
      '#settings-comparison',
      '#settings-reading',
      '#settings-storage',
      '#settings-email',
      '#local-tools',
      '#settings-pdf',
      '#settings-model',
    ]) {
      const link = page.locator('.settings-nav a[href="' + hash + '"]');
      await link.click();
      await settle();
      if ((await link.getAttribute('aria-current')) !== 'location')
        throw Error('Settings navigation did not mark its destination');
      const visible = page.locator('.settings-content > section:visible');
      if ((await visible.count()) !== 1 || (await visible.getAttribute('id')) !== hash.slice(1))
        throw Error('Settings must show just the selected section: ' + hash);
      const visibleHeading = await page.evaluate((hash) => {
        const target = document.querySelector(hash),
          tabs = document
            .querySelector('nav[aria-label="Workspace sections"]')
            .getBoundingClientRect();
        return target.getBoundingClientRect().top >= tabs.bottom - 1;
      }, hash);
      if (!visibleHeading) throw Error('Settings destination is hidden behind navigation: ' + hash);
      await audit('settings-navigation-' + hash.slice(1), hash + '>h2');
      if (hash === '#settings-pdf') {
        await page.locator('#pdf-setup-form summary').click();
        await page.locator('#pdf-setup-form [name=python]').fill('unsaved draft');
      }
    }
    const findSetting = page.locator('#settings-filter');
    await findSetting.fill('unsaved draft');
    if (await page.locator('.settings-group [data-topics]:visible').count())
      throw Error('Settings search matched a private input');
    await findSetting.fill('line spacing');
    const readingLink = page.locator('.settings-nav a[href="#settings-reading"]');
    if (!(await readingLink.isVisible()) || await page.locator('.settings-nav a:visible').count() !== 1)
      throw Error('Settings search did not isolate the reading section');
    await readingLink.click();
    await page.locator('#settings-reading').waitFor();
    if (await findSetting.inputValue()) throw Error('Settings search did not clear on navigation');
    await findSetting.fill('matching details');
    await page.locator('.settings-nav a[href="#settings-comparison"] > small').click();
    await page.locator('#display-foldsame:focus').waitFor();
    await page.locator('#display-foldsame').check();
    await page.locator('#display-foldempty').check();
    await page.locator('#display-highlight').uncheck();
    await page.locator('#display-sites').uncheck();
    const comparison = () => page.evaluate(() => {
      const values = JSON.parse(sessionStorage.getItem('smart-jobseeker-display-v1'));
      return ['highlight','sites','foldsame','foldempty'].map(key =>
        String(values[key]) === document.documentElement.dataset[key] ? Number(values[key]) : '?').join('');
    });
    if (await comparison() !== '0011') throw Error('Comparison settings failed to apply');
    await findSetting.fill('underline');
    await page.locator('.settings-nav a[href="#settings-comparison"] > small').click();
    await page.locator('#display-marks input[value="tint"]:focus').waitFor();
    for (const [key, value] of Object.entries({ columns: 'stack', height: 'tall', marks: 'line' }))
      await page.locator('#display-' + key + ' input[value="' + value + '"]').check();
    const preview = await page.locator('.comparison-preview').evaluate(el => {
      const [first, second] = el.querySelectorAll('p');
      return second.getBoundingClientRect().top >= first.getBoundingClientRect().bottom &&
        getComputedStyle(first.querySelector('mark')).textDecorationLine === 'underline';
    });
    if (!preview) throw Error('Comparison preview did not follow display settings');
    await page.locator('#reset-comparison').click();
    const restored = await page.evaluate(() => {
      const { columns, height, marks } = JSON.parse(sessionStorage.getItem('smart-jobseeker-display-v1'));
      return columns === 'auto' && height === 'regular' && marks === 'tint';
    });
    if (!restored) throw Error('Comparison defaults did not restore the panel layout');
    if (await comparison() !== '1100') throw Error('Comparison reset failed');
    await findSetting.fill('duplicate search');
    await page.locator('.settings-nav a[href="#settings-list"] > small').click();
    await page.locator('#display-duplicatetools:focus').waitFor();
    if (await page.locator('#display-duplicatetools').isChecked())
      throw Error('Following a setting result changed the choice');
    await findSetting.fill('page copy');
    await page.locator('.settings-nav a[href="#settings-list"] > small').click();
    await page.locator('#display-copytools:focus').waitFor();
    await readingLink.click();
    await page.locator('#settings-reading').waitFor();
    const originalText = await extracted.inputValue();
    for (const [key, value] of Object.entries({
      typeface:'serif', leading:'wide', measure:'narrow', tracking:'open', paper:'warm',
      words:'wide', weight:'medium', printsize:'large',
    })) await page.locator('#display-' + key + ' input[value="' + value + '"]').check();
    await settle();
    const readerOK = await extracted.evaluate(el => {
      const sample = getComputedStyle(document.querySelector('.reading-preview p'));
      const text = getComputedStyle(el);
      const saved = JSON.parse(sessionStorage.getItem('smart-jobseeker-display-v1'));
      return saved.paper === 'warm' && saved.measure === 'narrow' && saved.tracking === 'open' &&
        saved.leading === 'wide' && saved.typeface === 'serif' && el.readOnly &&
        saved.words === 'wide' && saved.weight === 'medium' && saved.printsize === 'large' &&
        text.fontWeight === '600' && text.fontSize === sample.fontSize &&
        text.wordSpacing === sample.wordSpacing && parseFloat(text.wordSpacing) > 0 &&
        text.fontFamily === sample.fontFamily && text.fontFamily.includes('Georgia') &&
        text.lineHeight === sample.lineHeight && text.letterSpacing === sample.letterSpacing;
    });
    if (!readerOK || originalText !== await extracted.inputValue())
      throw Error('Reading preferences changed the text or disagreed with the preview');
    await audit('reading-preferences', '#settings-reading>h2');
    await page.locator('#reset-reading').click();
    await page.locator('.settings-nav a[href="#settings-pdf"]').click();
    const pythonPath = page.locator('#pdf-setup-form [name=python]');
    await pythonPath.waitFor({state: 'visible'});
    if ((await pythonPath.inputValue()) !== 'unsaved draft')
      throw Error('Changing settings sections lost an unsaved edit');
    await pythonPath.clear();
    await page.locator('.settings-nav a[href="#settings-interface"]').click();
    await page.locator('#display-text input[value="larger"]').check();
    await page.setViewportSize({width:320,height:844});
    await settle();
    const picker = page.locator('#settings-picker');
    const settingsMenu = page.locator('#settings-links');
    if (!(await picker.isVisible()) || await settingsMenu.isVisible())
      throw Error('Small panels should start with the settings list folded');
    await picker.click();
    await settingsMenu.waitFor({state:'visible'});
    const splitWords = await page.locator('.workspace-nav a,.settings-nav a:visible').evaluateAll(links =>
      links.some(link => [...link.childNodes].some(node => {
        if (node.nodeType !== Node.TEXT_NODE || !node.textContent.trim()) return false;
        const range = document.createRange();
        range.selectNodeContents(node);
        return range.getClientRects().length > 1;
      })));
    if (splitWords) throw Error('A navigation label split across lines at 320px');
    await readingLink.press('Escape');
    if (await settingsMenu.isVisible() || !(await picker.evaluate(el => el === document.activeElement)))
      throw Error('Closing settings should return focus to the picker');
    await findSetting.fill('serif');
    await readingLink.click();
    await page.locator('#display-typeface input[value="system"]:focus').waitFor();
    if (await settingsMenu.isVisible() || await findSetting.inputValue())
      throw Error('Selecting a search result left the narrow menu open');
    await picker.click();
    await page.locator('.settings-nav a[href="#settings-interface"]').click();
    await page.locator('#settings-interface>h2:focus').waitFor();
    await page.setViewportSize({width:1440,height:900});
    await settle();
    await page.locator('#display-accent input[value="plum"]').check();
    await page.locator('#display-density input[value="relaxed"]').check();
    await page.locator('#workspace-pane').evaluate(el => { el.scrollTop = 0; });
    const tabsFit = await page.locator('.workspace-nav').evaluate(nav => {
      const strip = nav.getBoundingClientRect();
      return [...nav.querySelectorAll('a')].every(a => a.getBoundingClientRect().bottom <= strip.bottom + 1)
        && strip.bottom <= document.querySelector('.settings-heading').getBoundingClientRect().top + 1;
    });
    if (!tabsFit) throw Error('A workspace tab extends into the page below');
    const viewButton = page.locator('#quick-view summary');
    await viewButton.click();
    await page.locator('#quick-view [data-list-view="dates"]').click();
    if (await page.locator('#quick-view[open]').count() || !(await viewButton.evaluate(el => el === document.activeElement)))
      throw Error('A quick view change should return to Jobs');
    await viewButton.click();
    await page.locator('#quick-undo').click();
    await viewButton.click();
    await page.locator('#job-list-options').click();
    await page.locator('#settings-list').waitFor({ state: 'visible' });
    const listView = name => page.locator('#settings-list [data-list-view="' + name + '"]');
    await page.setViewportSize({width:246,height:844});
    await settle();
    const intactTabs = await page.locator('.workspace-nav a').evaluateAll(tabs => tabs.every(tab =>
      [...tab.childNodes].filter(node => node.nodeType === Node.TEXT_NODE).every(node =>
        [...node.textContent.matchAll(/\S+/g)].every(word => {
          const range = document.createRange();
          range.setStart(node, word.index);
          range.setEnd(node, word.index + word[0].length);
          return range.getClientRects().length === 1;
        }))));
    if (!intactTabs) throw Error('A workspace tab split a word at the narrowest width');
    const shortLabels = await page.locator('.mobile-workspace-switch button, #settings-list .list-jumps button')
      .evaluateAll(buttons => buttons.length === 7 && buttons.every(button => {
        const range = document.createRange();
        range.selectNodeContents(button);
        return range.getClientRects().length === 1 && button.scrollWidth <= button.clientWidth + 1;
      }));
    if (!shortLabels) throw Error('A shortcut label wrapped or overflowed at the narrowest width');
    await page.setViewportSize({width:1440,height:900});
    await settle();
    await page.locator('#display-titles').check();
    await page.locator('#display-duplicatetools').check();
    await listView('compare').click();
    await listView('dates').click();
    if (await page.locator('#jobs .score:visible').count() ||
        await page.locator('#jobs .job-facts time:visible').count() !== 4)
      throw Error('Date view did not show the expected job dates');
    await page.locator('#undo-view').click();
    if (await listView('compare').getAttribute('aria-pressed') !== 'true' ||
        !(await page.locator('#display-titles').isChecked()) ||
        !(await page.locator('#display-duplicatetools').isChecked()) ||
        await page.locator('#jobs .list-source:visible').count() !== jobs.length)
      throw Error('Undo changed the layout, job menu or previous list view');
    await page.locator('[data-jump="list-menu"]').click();
    await page.locator('#list-menu:focus').waitFor();
    await page.locator('#reset-list').click();
    if (await page.locator('#display-titles').isChecked())
      throw Error('The job list reset left enlarged titles on');
    for (const id of ['source', 'posted', 'seen', 'lastseen', 'boldcompany', 'stacked', 'listingtools', 'formtools', 'copytools', 'duplicatetools'])
      await page.locator('#display-' + id).check();
    for (const id of ['scores', 'stages', 'availability', 'dividers', 'remote'])
      await page.locator('#display-' + id).uncheck();
    const appearanceOK = await page.evaluate(() => {
      const { accent, text, density } = document.documentElement.dataset;
      const labels = [...document.querySelectorAll('#jobs :is(.job-select, .job-review-select)')];
      const details = [...document.querySelectorAll('#jobs :is(.score, .job-list-stage, .job-availability)')];
      const saved = JSON.parse(sessionStorage.getItem('smart-jobseeker-display-v1'));
      const rows = [...document.querySelectorAll('#jobs .job')];
      const menus = rows.every(row => {
        const menu = row.querySelector('.job-more > summary');
        const title = row.querySelector('.job-title');
        return menu && menu.getAttribute('aria-label')?.includes(title.textContent) &&
          getComputedStyle(menu, '::before').content === 'none' &&
          menu.getBoundingClientRect().left >= title.getBoundingClientRect().right &&
          getComputedStyle(row.querySelector('.job-location')).display === 'block' &&
          Number(getComputedStyle(row.querySelector('.job-company')).fontWeight) >= 600;
      });
      return menus && saved.listingtools && saved.formtools && saved.copytools && saved.duplicatetools && saved.stacked && saved.boldcompany && saved.lastseen &&
        saved.dividers === false && saved.remote === false &&
        saved.source && saved.posted && saved.seen &&
        saved.accent === 'plum' && saved.availability === false && accent === saved.accent &&
        text === 'larger' && density === 'relaxed' && labels.length && details.length &&
        labels.every(label => label.getBoundingClientRect().right <=
          label.closest('.job').querySelector('.job-title').getBoundingClientRect().left) &&
        details.every(detail => getComputedStyle(detail).display === 'none');
    });
    if (!appearanceOK) throw Error('Enlarged job list or saved display options did not match');
    const displayedDays = await page.locator('#jobs .job-facts time:visible')
      .evaluateAll(days => days.map(day => day.dateTime));
    if ((await page.locator('#jobs .list-source:visible').count()) !== jobs.length ||
        (await page.locator('#jobs .list-seen:visible').count()) !== 1 ||
        (await page.locator('#jobs .list-lastseen:visible').count()) !== 1 ||
        (await page.locator('#jobs .job-remote:visible').count()) ||
        displayedDays.length !== 4 || displayedDays.some(day => day !== '2026-03-23'))
      throw Error('Job list sources or UTC dates did not match the saved listings');
    await page.locator('#reset-list').click();
    if (!(await page.locator('#jobs .job-list-stage').first().isVisible()) ||
        (await page.locator('#jobs .job-facts:visible').count()) ||
        (await page.locator('#jobs .job-remote:visible').count()) !== 1 ||
        (await page.locator('html').getAttribute('data-accent')) !== 'plum')
      throw Error('Restoring job list defaults changed appearance or left extra details');
    await page.locator('#display-source').check();
    await page.locator('.settings-nav a[href="#settings-interface"]').click();
    await page.locator('#reset-display').click();
    if ((await page.locator('html').getAttribute('data-source')) !== 'true')
      throw Error('Restoring appearance changed the job list');
    await page.locator('.settings-nav a[href="#settings-list"]').click();
    await page.locator('#reset-list').click();
    await page.locator('.settings-nav a[href="#settings-interface"]').click();
    // Resets apply to one section. Undo survives a visit to a different section.
    await page.locator('#undo-reset-display').click();
    if (await page.locator('html').getAttribute('data-accent') !== 'plum')
      throw Error('Undo did not restore the appearance');
    await page.locator('#reset-display').click();
    for (const id of ['hints', 'reveals', 'press']) await page.locator('#display-' + id).uncheck();
    if (await page.locator('#settings-interface [data-changed]').count() !== 3 ||
        await page.locator('#settings-interface .display-row small:visible').count() ||
        await page.locator('#undo-reset-display').isVisible())
      throw Error('Appearance edits left stale undo or incorrect descriptions');
    await page.locator('.settings-nav a[href="#settings-list"]').click();
    if (await page.locator('#settings-list').evaluate(el => getComputedStyle(el).animationName) !== 'none')
      throw Error('Panel animation did not switch off');
    await page.locator('#undo-reset-list').click();
    if (!(await page.locator('#display-source').isChecked()))
      throw Error('Appearance edits discarded the job list undo');
    await page.locator('#reset-list').click();
    await page.locator('.settings-nav a[href="#settings-interface"]').click();
    await page.locator('#reset-display').click();
    await page.locator('#display-density input[value="compact"]').check();
    await page.locator('#display-motion input[value="reduced"]').check();
    await settle();
    const appearanceOptions = await page.evaluate(() => ({
      density: document.documentElement.dataset.density,
      motion: document.documentElement.dataset.motion,
    }));
    if (appearanceOptions.density !== 'compact' || appearanceOptions.motion !== 'reduced')
      throw Error('Appearance setting did not apply');
    const resetButton = page.locator('#reset-panel-sizes');
    await resetButton.hover();
    await page.mouse.down();
    const reducedStyle = await resetButton.evaluate((el) => ({
      transition: getComputedStyle(el).transitionDuration,
      transform: getComputedStyle(el).transform,
    }));
    await page.mouse.up();
    if (reducedStyle.transition !== '0s' || reducedStyle.transform !== 'none')
      throw Error('Reduced motion did not disable transitions and pressed movement');
    await page.locator('#display-motion input[value="system"]').check();
    await page.emulateMedia({ reducedMotion: 'reduce' });
    if ((await resetButton.evaluate((el) => getComputedStyle(el).transitionDuration)) !== '0s')
      throw Error('System reduced-motion preference was ignored');
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    if ((await resetButton.evaluate((el) => getComputedStyle(el).transitionDuration)) === '0s')
      throw Error('Standard interaction feedback did not resume');
    await page.locator('#display-motion input[value="reduced"]').check();
    await audit('appearance-motion-preferences', '#settings-interface>h2');
    await resetButton.click();
    if ((await page.locator('.pdf-page-frame').evaluate((el) => el.style.height)) !== '')
      throw Error('Reset did not clear page height');
    await page.screenshot({ path: path.join(scratch, 'settings-desktop.png') });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.evaluate(() => focusWorkspaceRegion('workspace-pane'));
    await settle();
    await page.screenshot({ path: path.join(scratch, 'settings-mobile.png') });
    if (
      (await page
        .locator('#settings-interface .display-options')
        .evaluate((el) => getComputedStyle(el).gridTemplateColumns.split(' ').length)) !== 1
    )
      throw Error('Narrow appearance controls did not stack');
    await page.evaluate(() => {
      window.__layoutOriginalSetItem = Storage.prototype.setItem;
      Storage.prototype.setItem = function (key, value) {
        if (String(key).startsWith('smart-jobseeker-'))
          throw new DOMException('Fictional blocked preference storage', 'SecurityError');
        return window.__layoutOriginalSetItem.call(this, key, value);
      };
    });
    await page.locator('#display-density input[value="standard"]').check();
    if (
      !(await page.locator('#layout-preferences-status').innerText()).includes(
        'blocked saving preferences',
      )
    )
      throw Error('Blocked preference storage was not reported');
    if ((await page.evaluate(() => document.documentElement.dataset.density)) !== 'standard')
      throw Error('Blocked storage prevented the appearance change');
    await audit('blocked-preference-storage');
    await page.evaluate(() => {
      Storage.prototype.setItem = window.__layoutOriginalSetItem;
      delete window.__layoutOriginalSetItem;
    });
    await page.locator('#display-density input[value="compact"]').check();
    if (
      !(await page.locator('#layout-preferences-status').innerText()).includes('Saved for this tab')
    )
      throw Error('Preference status did not recover after storage became available');
    for(const [width,height,factor] of [[1440,900,1],[768,1024,1],[320,844,1],[1280,960,4]]){
      if (!browserZoom && factor !== 1) continue;
      await page.setViewportSize({width,height});
      await zoom(factor);
      const expected=await page.evaluate(job=>{
        const name='Avery'+ 'x'.repeat(175);
        const text='Dear hiring team,\n\nI built fictional measurement tools.\n\nKind regards,\n'+name;
        showLetter(job,{kind:'cover_letter',notice:'Fictional signature layout check.',paragraphs:[{text:'I built fictional measurement tools.',facts:[1]}],facts:['Built fictional measurement tools.'],framing:{opening:'Dear hiring team,',closing:'Kind regards,'},signature:{status:'available',text:name},text},'fictional-context');
        return text;
      },jobs[0].job);
      const workspaceButton=page.getByRole('button',{name:'Workspace',exact:true});
      if(await workspaceButton.isVisible())await workspaceButton.click();
      await page.locator('#packet p').filter({hasText:/^Averyx+$/}).scrollIntoViewIfNeeded();
      if(await page.locator('textarea[aria-label="Editable Cover letter draft"]').inputValue()!==expected)throw Error('Canonical signature text was lost in the editor');
      await audit('profile-signature-'+width+'@'+factor);
      if(width===1440||width===320)await page.screenshot({path:path.join(scratch,'signature-'+width+'.png')});
    }
    for(const status of ['missing','invalid']){
      await page.setViewportSize({width:320,height:844});
      await zoom(1);
      await page.evaluate(({job,status})=>showLetter(job,{kind:'cover_letter',notice:'Fictional missing-name check.',paragraphs:[{text:'I built fictional measurement tools.',facts:[1]}],facts:['Built fictional measurement tools.'],signature:{status}},'fictional-context'),{job:jobs[0].job,status});
      const workspaceButton=page.getByRole('button',{name:'Workspace',exact:true});
      if(await workspaceButton.isVisible())await workspaceButton.click();
      if(!await page.locator('#packet .review-label').filter({hasText:status==='invalid'?'profile name could not be used':'Add your name in Profile'}).isVisible())throw Error('Missing or invalid signature was not disclosed');
      await audit('profile-signature-'+status);
    }
    build = {
      executableSha256: crypto
        .createHash('sha256')
        .update(fs.readFileSync(executable))
        .digest('hex'),
      browser: await cdp.send('Browser.getVersion'),
      debuggingTransport: 'pipe',
      playwright: require(
        path.join(repo, 'target/layout-qa/node_modules/playwright-core/package.json'),
      ).version,
      compiledAssets: !options['source-assets'],
      commit: process.env.GITHUB_SHA || null,
      freeMemoryAfter: os.freemem(),
    };
    completed=true;
    if (errors.length || failures.length) process.exitCode = 1;
  } catch(error){
    fatal=error;process.exitCode=1;
    if(page)try{
      fs.writeFileSync(path.join(scratch,'failure-geometry.json'),JSON.stringify(await bounded(page.evaluate(()=>({viewport:{width:innerWidth,height:innerHeight},elements:[...document.querySelectorAll('.resize-divider,.pdf-page-frame,#license-dialog')].map(el=>({label:el.getAttribute('aria-label'),rect:el.getBoundingClientRect().toJSON()}))})),'Failure geometry',3000),null,2));
      await bounded(page.screenshot({path:path.join(scratch,'failure.png')}),'Failure screenshot',3000);
    }catch(captureError){errors.push('Failure capture: '+captureError.message);}
  }
  finally {
    const cleanupErrors=[];
    try{if(context)await bounded(context.close(),'Browser context shutdown',10000);}catch(error){cleanupErrors.push('Browser context: '+error.message);}
    try{if(browser?.isConnected())await bounded(browser.close(),'Browser process shutdown',10000);}catch(error){cleanupErrors.push('Browser process: '+error.message);}
    try{
      const exited=new Promise((resolve,reject)=>{
        if(child.exitCode!==null||child.signalCode!==null)return resolve();
        child.once('exit',resolve);child.once('error',reject);
      });
      if(child.exitCode===null&&child.signalCode===null)child.stdin.end();
      try { await bounded(exited,'Local app shutdown',10000); }
      catch(error) {
        child.kill();
        await bounded(exited,'Forced local app shutdown',5000);
        throw error;
      }
      if (child.exitCode !== 0) throw Error(`Local app exited with ${child.exitCode ?? child.signalCode}`);
    }catch(error){cleanupErrors.push(error.message);}
    if(cleanupErrors.length)process.exitCode=1;
    const redact=text=>String(text).replace(/[a-f0-9]{64}/gi,'[redacted]');
    fs.writeFileSync(path.join(scratch,'results.json'),JSON.stringify({completed,phase,build,browserZoom,cases,keyboardSplits,accessibilityChecks,savedEmail,failures,scriptErrors:errors.map(redact),error:fatal?redact(fatal.stack||fatal.message):null,cleanup:{errors:cleanupErrors.map(redact),appExited:child.exitCode!==null||child.signalCode!==null}},null,2));
    console.log(JSON.stringify({scratch,completed,compiledAssets:!options['source-assets'],browserZoom,cases:cases.length,accessibilityChecks:accessibilityChecks.length,failures:failures.length,scriptErrors:errors.length,phase,cleanupErrors:cleanupErrors.length,examples:failures.slice(0,5)}));
    if(fatal)console.error(redact(fatal.stack||fatal.message));
  }
})().catch((error) => {
  console.error(error.message.replace(/[a-f0-9]{64}/g, '[redacted]'));
  process.exitCode = 1;
});
