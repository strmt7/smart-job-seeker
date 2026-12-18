'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Fictional records exercise the shipped renderer without opening a server.
function savedPreview(scenario) {
  const digest = 'a'.repeat(64);
  const views = [{kind:'page', section:1, scope_view:1, field_count:0},
    {kind:'frame', label:'References', section:1, scope_view:2, field_count:1,
      fields:[{label:'Supervisor — Full name', required:true}]}];
  const sections = [{status:'stopped', view:1, reason:'no_forward_control'}];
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
    rehearsal:{scope:'fictional_saved_form', halted:scenario !== 'legacy', sections, fields:[]}};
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
      for (const scenario of ['required', 'legacy', 'final', 'incomplete']) {
        await page.evaluate(preview => {
          document.querySelector('section').replaceChildren(
            window.WaypointSourceCopies.previewView(preview, window.element, {inline:true}));
        }, savedPreview(scenario));
        const select = page.getByLabel('Saved page view');
        const selected = Number(await select.inputValue()) + 1;
        const expected = {required:'Supervisor — Full name', legacy:'No next step was found in this section.',
          final:'Summary answers verified', incomplete:'One embedded page could not be inspected.'};
        assert.ok(await page.getByText(expected[scenario], {exact:true}).first().isVisible(), scenario);
        assert.equal(await page.getByText('Summary answers verified', {exact:true}).count(),
          scenario === 'final' ? 1 : 0);
        if (scenario === 'incomplete') {
          assert.ok(await page.getByText('Summary needs review', {exact:true}).isVisible());
          assert.equal(await page.getByText(/verified in the saved summary/).count(), 0);
        }
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        await page.screenshot({path:file(width + '-' + scenario + '.png'), fullPage:true});
        await select.selectOption('0');
        assert.equal(await select.inputValue(), '0');
        if (scenario === 'required') assert.equal(await page.getByText(expected.required, {exact:true}).count(), 0);
        result.cases.push({width, scenario, selected});
      }
    }
  } finally {
    await context.close();
  }
}

module.exports = {checkHandoff};
