'use strict';
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

// Fictional records exercise the shipped renderer without opening a server.
function savedPreview(scenario) {
  const digest = 'a'.repeat(64);
  const views = [{kind:'page', section:1, scope_view:1, field_count:0},
    {kind:'frame', label:'References', section:1, scope_view:2, field_count:1,
      fields:[{label:'Supervisor — Full name', label_truncated:false, required:true}]}];
  const sections = [{status:'stopped', view:1, reason:'no_forward_control'}];
  if (scenario === 'entry-image') {
    const preview = savedPreview('final');
    const field = {view:2, kind:'text', label:'Supervisor — Full name',
      summary_key:{sections:['Supervisor'],label:'Full name'}, native_verified:true,
      status:'visually_matched', native_value:'fictional value'};
    preview.rehearsal.fields = [field];
    preview.rehearsal.visual_gate = {required:true, available:true, targets:[
      {view:2, phase:'before_entry', label:field.label, status:field.status}]};
    return {...preview, final_review_image_verified:false, final_review_entry_issue:0};
  }
  if (scenario === 'empty') {
    return {views:[{...views[0],fields:[]}],model_admission:{mode:'unused'},
      rehearsal:{scope:'fictional_saved_form',halted:true,fields:[],
        sections:[{status:'stopped',view:1,reason:'no_editable_fields'}],
        visual_gate:{required:true,available:false,targets:[]}}};
  }
  if (scenario === 'documents') {
    const cv = {label:'Work history — CV',kind:'file',required:true,label_truncated:false,
      control:{selector:'#cv',logical:{selector:'form > input',scopes:[]}}};
    const missing = {label:'Credentials — License',kind:'file',required:true,label_truncated:false};
    const warnings = ['Model flagged a field for manual review: ' + missing.label,
      '2 required field(s), such as attachments, dates or checkboxes, are not covered by these profile suggestions. Review them separately.',
      'Required field needs review: ' + cv.label,'Required field needs review: ' + missing.label,
      'Check the document language.'];
    return {views:[views[0],{...views[1],label:'Documents',fields:[cv,missing],field_count:2}],
      rehearsal:{scope:'fictional_saved_form',halted:true,
        sections:[...sections,{status:'stopped',view:2,reason:'required_fields_unverified',
          unverified_required_fields:[missing.label]}],
        fields:[{...cv,view:2,native_verified:true,status:'visually_matched'}],
        fact_plans:[{view:2,status:'proposed',proposed_fields:0,warnings}]}};
  }
  if (scenario === 'required') {
    sections.push({status:'stopped', view:2, reason:'required_fields_unverified',
      unverified_required_fields:['Supervisor — Full name']});
  } else if (scenario === 'legacy') {
    sections.push({status:'stopped', view:2, reason:'no_forward_control'});
  } else {
    sections.push({status:'stopped', view:2, reason:'no_editable_fields', review_view:3});
    views.push({kind:'frame', label:'References', section:1, scope_view:2, field_count:0,
      review_observation:true, observed_after_view:2, final_review:true,
      final_summary:{scope:'offline_saved_summary', status:'answers_verified',
        native_revalidated:true, native_incomplete:false, expected_count:1, matched_count:1}});
  }
  return {views, truncated:false, uninspected_frames:scenario === 'incomplete' ? 1 : 0,
    manifest_sha256:digest, replay:{external_delivery:'not_performed_by_replay', blocked:0,
      cached_non_read_replies:0, unmanaged_child_sessions:0, unreplayed_transports:0,
      network_isolation:{loopback_exempt:false}, isolation_recheck:{manifest_sha256:digest}},
    rehearsal:{scope:'fictional_saved_form', halted:scenario !== 'legacy', sections, fields:[],
      fact_plans:scenario === 'required' ? [{view:2,status:'proposed',proposed_fields:0,
        warnings:['Required field needs review: Supervisor — Full name']}] : []}};
}

function savedPng(name, image_base64) {
  const sha256 = createHash('sha256').update(Buffer.from(image_base64, 'base64')).digest('hex');
  return {name, sha256, image_base64};
}

// Generate both views of the same fictional review without fetching any assets.
async function overviewImages(page) {
  const [original, enlarged] = await page.evaluate(() => {
    const canvas = document.createElement('canvas');
    canvas.width = 640;
    canvas.height = 448;
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = '#222';
    ctx.font = 'bold 19px sans-serif';
    ctx.fillText('Review application', 24, 40);
    ctx.font = '16px sans-serif';
    ctx.fillText('Supervisor', 24, 68);
    ctx.fillText('Full name     Alex Example', 24, 96);
    const zoom = document.createElement('canvas');
    zoom.width = 512;
    zoom.height = 256;
    const scaled = zoom.getContext('2d');
    scaled.imageSmoothingEnabled = false;
    scaled.drawImage(canvas, 0, 0, 256, 128, 0, 0, 512, 256);
    return [canvas, zoom].map(image => image.toDataURL('image/png').split(',')[1]);
  });
  return [savedPng('0003.png', original), savedPng('0004.png', enlarged)];
}

async function groupedImage(page, lines) {
  const image_base64 = await page.evaluate(lines => {
    const canvas = document.createElement('canvas');
    canvas.width = 608;
    canvas.height = 288;
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = '#aaa';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.font = '36px sans-serif';
    ctx.textBaseline = 'middle';
    lines.forEach((text, i) => {
      ctx.fillStyle = 'white';
      ctx.fillRect(8, i * 96 + 8, 592, 80);
      ctx.fillStyle = '#222';
      ctx.fillText(text, 28, i * 96 + 48);
    });
    return canvas.toDataURL('image/png').split(',')[1];
  }, lines);
  return savedPng('0011.png', image_base64);
}

async function checkImage(page, alt, image, width, height) {
  const field = page.getByAltText('Saved view of ' + alt, {exact:true});
  assert.ok(await field.evaluate(async (img, {base64, width, height}) => {
    await img.decode();
    const box = img.getBoundingClientRect();
    return img.currentSrc === 'data:image/png;base64,' + base64
      && img.naturalWidth === width && img.naturalHeight === height && box.width > 0 && box.height > 0
      && box.left >= 0 && box.right <= innerWidth && box.top >= 0 && box.bottom <= innerHeight;
  }, {base64:image.image_base64, width, height}));
}

// Only serve the exact saved attempt and explicitly selected fictional image.
async function mountSavedPreview(page, preview, image) {
  await page.evaluate(({preview, image}) => {
    const host = document.querySelector('section');
    host.dataset.reads = '0';
    host.dataset.images = '0';
    const api = async (route, body) => {
      if (body.id !== 'job' || body.attempt_id !== 'saved') throw Error('Unexpected saved attempt');
      if (route === '/api/attempts/screenshot' && image && body.name === image.name) {
        host.dataset.images = String(Number(host.dataset.images) + 1);
        return image;
      }
      if (route !== '/api/attempts/source-page-details') throw Error('Unexpected saved evidence');
      host.dataset.reads = String(Number(host.dataset.reads) + 1);
      return {job_id:'job',attempt_id:'saved',details:{kind:'recorded_preview',status:'complete',preview}};
    };
    host.replaceChildren(window.WaypointSourceCopies.savedPageDetails('job','saved',{element:window.element,api}));
    window.scrollTo(0,0);
  }, {preview, image});
}

// Reopen a long synthetic record through the normal disclosure.
async function checkFieldHandoff(page, file, width, scenario) {
  const arabic = scenario === 'image-rtl';
  const conditional = scenario === 'conditional-change';
  const grouped = scenario === 'image-grouped';
  const visual = arabic || grouped || scenario === 'image-check';
  const city = arabic ? 'المدينة' : visual ? 'Πόλη' : 'City';
  const current = arabic ? 'العنوان الحالي' : visual ? 'Τρέχουσα διεύθυνση' : 'Current address';
  const country = arabic ? 'بلد الإقامة' : visual ? 'Χώρα' : 'Country';
  const expected = arabic
    ? 'العنوان الحالي · المدينة · Text verified in form · Check the label and value in the image'
    : grouped
    ? 'Τρέχουσα διεύθυνση · Πόλη · Text verified in form · image review failed'
    : visual
    ? 'Τρέχουσα διεύθυνση · Πόλη · Text verified in form · Check the label and value in the image'
    : 'Current address · City · This answer could no longer be verified. Check it again.';
  const address = {view:2, kind:'text', label:city, summary_key:{sections:[current], label:city},
    status:visual ? 'visual_unobserved' : 'changed_after_entry', native_verified:visual};
  if (arabic) address.native_value = 'المنصورة';
  const choice = {view:visual ? 1 : 2, kind:'select', label:country,
    status:visual ? 'visually_matched' : 'entry_unverified', native_verified:visual};
  const preview = {
    views:[{kind:'page', section:1, scope_view:1, fields:[{label:country}]},
      {kind:'page', section:visual ? 1 : 2, scope_view:1, field_count:40,
        fields:[{label:city,required:true}, {label:country}, {label:city},
          ...Array.from({length:37}, (_, i) => ({label:'Additional field ' + (i + 1)}))]}],
    rehearsal:{scope:'fictional_saved_form', halted:true, fields:visual ? [choice,address] : [address,choice],
      sections:[visual ? {view:1,status:'conditional_reinspection',next_view:2}
        : {view:1,status:'advanced',to:2,control:'Continue'}]},
  };
  if (conditional) {
    preview.views[1].independent_entry = {blocked:false};
    preview.views.push({...preview.views[1], fields:[{label:country}], field_count:1});
    choice.view = 3;
    preview.rehearsal.sections.push(
      {view:2, status:'conditional_reinspection', next_view:3},
      {view:3, status:'stopped', reason:'field_changed', changed_entry:1});
  }
  const image = grouped || conditional
    ? await groupedImage(page, [current, city, conditional ? 'Harbor City' : 'Θεσσαλονίκη']) : null;
  if (conditional) {
    Object.assign(address, {image:image.name, sha256:image.sha256});
  } else if (grouped) {
    preview.rehearsal.grouped_readback_enabled = true;
    Object.assign(address, {status:'visual_review_failed', image:'0009.png', sha256:'a'.repeat(64),
      detail_image:'0010.png', detail_sha256:'b'.repeat(64),
      focused_image:{image:image.name, sha256:image.sha256},
      transcription:{coverage_recheck:{scope:'same_native_field_detail', attempts:2, status:'failed',
        image_layout:'matched_text_pixels_1x'}}});
  }
  await mountSavedPreview(page, preview, image);
  const opener = page.getByText('Saved page details', {exact:true});
  const select = page.getByLabel('Saved page view');
  const warning = page.getByText(expected, {exact:true});
  for (const reads of [1,2]) {
    await opener.press('Enter');
    await select.waitFor();
    assert.equal(await select.inputValue(), '1', scenario);
    if (visual) assert.deepEqual(await select.locator('option').allTextContents(), ['Page', 'Page · Update 1']);
    assert.equal(await warning.count(), 1);
    if (arabic) assert.equal(await page.getByText('المنصورة', {exact:false}).count(), 0);
    assert.ok(await warning.evaluate(node => {
      const box = node.getBoundingClientRect();
      return box.top >= 0 && box.height > 0 && box.bottom <= innerHeight && node.classList.contains('review-label');
    }));
    assert.ok(await opener.evaluate(node => document.activeElement === node));
    assert.equal(await page.locator('section').getAttribute('data-reads'), String(reads));
    assert.equal(await page.getByText('Summary answers verified', {exact:true}).count(), 0);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    if (conditional) {
      await page.getByRole('button', {name:'View where entry stopped', exact:true}).click();
      assert.equal(await select.inputValue(), '2');
      assert.equal(await warning.count(), 0);
      assert.ok(await page.getByText('Country · Entry could not be verified', {exact:true}).isVisible());
      await page.getByRole('button', {name:'Return to affected field', exact:true}).click();
      assert.equal(await select.inputValue(), '1');
      assert.ok(await warning.isVisible());
      await page.evaluate(() => window.scrollTo(0,0));
    }
    if (reads === 1) {
      await select.selectOption('0');
      assert.equal(await warning.count(), 0);
      await opener.press('Enter');
      await select.waitFor({state:'detached'});
    }
  }
  if (conditional) {
    assert.equal(await page.locator('section').getAttribute('data-images'), '0');
    await page.getByRole('button', {name:'View original image', exact:true}).click();
    await checkImage(page, 'Current address · City', image, 608, 288);
    assert.equal(await page.locator('section').getAttribute('data-images'), '1');
    assert.ok(await warning.isVisible());
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  } else if (grouped) {
    assert.equal(await page.locator('section').getAttribute('data-images'), '0');
    await page.getByRole('button', {name:'View rechecked field', exact:true}).press('Enter');
    await checkImage(page, 'Τρέχουσα διεύθυνση · Πόλη', image, 608, 288);
    assert.equal(await page.locator('section').getAttribute('data-images'), '1');
    assert.ok(await warning.isVisible());
    assert.equal(await page.getByText('Summary answers verified', {exact:true}).count(), 0);
  }
  await page.screenshot({path:file(width + '-' + scenario + '.png')});
  return {width,scenario,selected:Number(await select.inputValue()) + 1};
}

// A verified fictional selection precedes a separate account page. No login is attempted.
async function checkAccountWall(page, file, width) {
  const image = await groupedImage(page, ['Availability', 'Schedule', 'Morning']);
  const barriers = ['Sign-in required'];
  const preview = savedPreview('required');
  preview.views = [
    {kind:'page',scope_view:1,section:1,field_count:1,fields:[{label:'Schedule',kind:'select'}],
      independent_entry:{blocked:false}},
    {kind:'page',scope_view:1,section:2,field_count:1,fields:[{label:'Password',required:true}],
      independent_entry:{blocked:true,barriers,barrier_count:1}},
  ];
  preview.rehearsal.sections = [{view:1,status:'advanced',to:2,control:'Continue'},
    {view:2,status:'stopped',reason:'page_needs_review',barriers}];
  preview.rehearsal.fields = [{view:1,kind:'select',label:'Schedule',native_verified:true,status:'visually_matched',
    native_value:'Morning',intended_value:'Morning',image:image.name,sha256:image.sha256}];
  await mountSavedPreview(page, preview, image);
  const select = page.getByLabel('Saved page view');
  const press = name => page.getByRole('button', {name,exact:true}).press('Enter');
  await page.getByText('Saved page details', {exact:true}).press('Enter');
  assert.equal(await select.inputValue(), '0');
  await press('Open manual review');
  assert.equal(await select.inputValue(), '1');
  await press('Review previous field checks');
  assert.equal(await select.inputValue(), '0');
  assert.ok(await select.evaluate(node => document.activeElement === node));
  assert.ok(await page.getByText('Schedule · Selection and image match', {exact:true}).isVisible());
  assert.equal(await page.getByText('Morning', {exact:false}).count(), 0);
  assert.equal(await page.locator('section').getAttribute('data-images'), '0');
  await press('View field image');
  await page.getByAltText('Saved view of Schedule').scrollIntoViewIfNeeded();
  await checkImage(page, 'Schedule', image, 608, 288);
  await press('View where entry stopped');
  assert.ok(await select.evaluate(node => document.activeElement === node));
  assert.ok(await page.getByText('Sign-in required',{exact:true}).isVisible());
  assert.ok(await page.getByText('Entry stopped before filling fields in this view.',{exact:true}).isVisible());
  assert.equal(await page.locator('img, input').count(), 0);
  assert.equal(await page.locator('section').getAttribute('data-images'), '1');
  assert.equal(await page.locator('section').getAttribute('data-reads'), '1');
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.screenshot({path:file(width + '-account-wall.png')});
  return {width,scenario:'account-wall',selected:Number(await select.inputValue()) + 1};
}

async function checkHandoff(browser, file, result) {
  const asset = name => fs.readFileSync(path.join(__dirname, '../web', name), 'utf8');
  const element = asset('app.js').split('\n').find(line => line.startsWith('function element('));
  assert.ok(element);
  const context = await browser.newContext({serviceWorkers:'block'});
  try {
    await context.route('**/*', route => {
      result.errors.push('Unexpected request');
      return route.abort();
    });
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    page.on('pageerror', error => result.errors.push(error.name));
    await page.goto('about:blank');
    await page.setContent('<!doctype html><meta charset="utf-8"><style>' + asset('style.css') +
      '</style><style>' + asset('workspace-theme.css') +
      '</style><section style="max-width:620px;margin:auto;padding:16px"></section>' +
      '<script>' + element + '</script><script>' + asset('source-copy.js') + '</script>');
    for (const width of [1440, 390]) {
      await page.setViewportSize({width, height:844});
      for (const scenario of ['required', 'legacy', 'final', 'incomplete', 'entry-image', 'documents', 'empty']) {
        const images = scenario === 'final' ? await overviewImages(page) : [];
        await page.evaluate(({preview, images}) => {
          if (images.length) {
            const [original, enlarged] = images;
            const view = preview.views.at(-1);
            preview.final_review_image_verified = true;
            preview.rehearsal.detail_zoom_enabled = true;
            Object.assign(view, {image:original.name,sha256:original.sha256});
            view.final_summary.overview_image = {image:enlarged.name, sha256:enlarged.sha256,
              source_sha256:original.sha256, layout:'white_margin_2x'};
          }
          const api = async (route, body) => {
            const image = images.find(item => item.name === body.name);
            if (route !== '/api/attempts/screenshot' || body.id !== 'job' || body.attempt_id !== 'saved'
                || !image) throw Error('Unexpected overview request');
            return image;
          };
          document.querySelector('section').replaceChildren(
            window.WaypointSourceCopies.previewView(preview, window.element,
              {inline:true, jobId:'job', attemptId:'saved', api}));
        }, {preview:savedPreview(scenario), images});
        const select = page.getByLabel('Saved page view');
        const selected = Number(await select.inputValue()) + 1;
        const expected = {required:'Supervisor — Full name', legacy:'No next step was found in this section.',
          documents:'Credentials — License', empty:'No editable fields were found. Check whether this position still accepts applications.',
          'entry-image':'Supervisor · Full name · A saved image is missing or has changed. Review this answer again.',
          final:'Summary answers verified', incomplete:'One embedded page could not be inspected.'};
        assert.ok(await page.getByText(expected[scenario], {exact:true}).first().isVisible(), scenario);
        if (scenario === 'documents') {
          assert.ok(await page.getByText('Check the document language.', {exact:true}).isVisible());
          assert.ok(await page.getByText(/Attachment and image match/).isVisible());
          assert.equal(await page.getByText(/field needs review|Model flagged|required field\(s\)/).count(), 0);
        }
        if (scenario === 'empty') {
          assert.equal(await page.getByText(/model settings|No fields were tested/).count(), 0);
        }
        if (scenario === 'required') {
          assert.ok(await page.getByText('Check this required field', {exact:true}).isVisible());
          assert.equal(await page.getByText(/Supervisor — Full name/).count(), 1);
          assert.equal(await page.getByText(/0 contact suggestions|No fields were tested/).count(), 0);
        }
        assert.equal(await page.getByText('Summary answers verified', {exact:true}).count(),
          scenario === 'final' ? 1 : 0);
        if (scenario === 'entry-image') {
          assert.equal(selected, 2);
          assert.equal(await page.getByText(/and image match|fictional value/i).count(), 0);
          assert.equal(await page.locator('.review-label:visible').count(), 1);
          await page.getByRole('button', {name:'View saved summary', exact:true}).click();
          assert.equal(await select.inputValue(), '2');
          assert.ok(await page.getByText('Summary needs review', {exact:true}).isVisible());
          assert.equal(await page.getByText(/verified in the saved summary/).count(), 0);
          await page.getByRole('button', {name:'Return to affected field', exact:true}).click();
          assert.equal(await select.inputValue(), '1');
        }
        if (scenario === 'incomplete') {
          assert.ok(await page.getByText('Summary needs review', {exact:true}).isVisible());
          assert.equal(await page.getByText(/verified in the saved summary/).count(), 0);
        }
        if (scenario === 'final') {
          await page.getByRole('button', {name:'View overview image', exact:true}).press('Enter');
          await checkImage(page, 'References', images[0], 640, 448);
          await page.getByRole('button', {name:'View enlarged overview', exact:true}).press('Enter');
          await checkImage(page, 'enlarged overview', images[1], 512, 256);
          assert.ok(await page.getByText(expected.final, {exact:true}).isVisible());
        }
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        await page.screenshot({path:file(width + '-' + scenario + '.png'), fullPage:true});
        await select.selectOption('0');
        assert.equal(await select.inputValue(), '0');
        assert.equal(await page.locator('img').count(), 0);
        if (scenario === 'required') {
          assert.equal(await page.getByText(expected.required, {exact:true}).count(), 0);
          await page.getByRole('button', {name:'View where entry stopped'}).click();
          assert.equal(await select.inputValue(), '1');
          assert.ok(await page.getByText(expected.required, {exact:true}).isVisible());
        }
        result.cases.push({width, scenario, selected});
      }
      for (const scenario of ['image-check', 'changed-entry', 'conditional-change', 'image-rtl', 'image-grouped']) {
        result.cases.push(await checkFieldHandoff(page, file, width, scenario));
      }
      result.cases.push(await checkAccountWall(page, file, width));
    }
  } finally {
    await context.close();
  }
}

module.exports = {checkHandoff};
