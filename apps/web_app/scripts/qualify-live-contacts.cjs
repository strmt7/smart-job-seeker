// Click the saved job and exercise the real app routes in an isolated browser.
// Only the ephemeral loopback address and test settings arrive over stdin.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {createInterface} = require('node:readline');

function contactsBridge() {
  const lines = createInterface({input: process.stdin, crlfDelay: Infinity});
  const messages = lines[Symbol.asyncIterator]();
  const interrupted = Promise.withResolvers();
  lines.once('close', interrupted.resolve);
  const read = async () => {
    const {value, done} = await messages.next();
    assert.ok(!done && value.length < 8 * 1024 * 1024, 'Incomplete workspace frame');
    return JSON.parse(value);
  };
  const seed = read();
  void messages.next().then(() => interrupted.resolve(), () => interrupted.resolve());
  const routes = new Set(['session-status','inspect-start','inspect-status','review-context',
    'rescan-start','open-link-status','navigation-cancel','history-advice-start','history-advice-status',
    'fill','visual-focus','visual-review-start','visual-review-status','visual-followup-stop'].map(name => 'POST /api/form/' + name));
  routes.add('POST /api/fit/batch');
  routes.add('POST /api/listing-description');
  routes.add('POST /api/jobs/selected');
  return {
    routes,
    server: seed.then(({origin, token, stale, transitions, narrow, replaceCareer}) => {
      assert.match(origin, /^http:\/\/127\.0\.0\.1:\d+$/);
      assert.ok(/^[a-f0-9]{64}$/.test(token));
      return {origin, token, stale, transitions, narrow, replaceCareer};
    }),
    observe(request, path, current) {
      if (path === '/api/form/inspect-start') {
        const body = request.postDataJSON();
        assert.equal(body.id, 'grouped-ui');
        assert.equal(body.visible, false);
        assert.equal(body.require_no_session, true);
        assert.equal(++current.inspected, 1);
      }
      if (path === '/api/form/fill') {
        assert.equal(request.postDataJSON().job_id, 'grouped-ui');
        assert.equal(request.postDataJSON().reviewed, true);
        assert.equal(++current.filled, current.rescans + 1);
      }
      if (path === '/api/form/rescan-start') {
        if (current.careerStop) {
          assert.deepEqual(Object.keys(request.postDataJSON()), ['session_id']);
          assert.equal(current.filled,0);
          assert.equal(++current.rescans,1);
          return;
        }
        if (current.blockedAt === 1 && current.reinspecting && !current.reselected) {
          assert.equal(request.postDataJSON().after_addition,undefined);
          assert.equal(current.filled,1);
          assert.equal(current.rescans,1);
          current.reinspecting = false;
          return;
        }
        assert.equal(request.postDataJSON().after_addition, true);
        assert.equal(request.postDataJSON().job_id, 'grouped-ui');
        assert.equal(current.conflict, 'questions_added');
        assert.equal(++current.rescans, current.filled);
      }
      if (path === '/api/form/navigation-cancel') {
        assert.equal(current.rescans, 1);
        assert.equal(++current.cancels, 1);
      }
      if (path === '/api/form/visual-review-start') current.visualStarts++;
      if (path === '/api/form/visual-followup-stop') {
        assert.equal(++current.stops, 1);
        assert.equal(request.postDataJSON().job_id, 'grouped-ui');
        assert.equal(current.followups, 1);
      }
      if (path === '/api/form/visual-focus') current.followups++;
      if (path === '/api/form/visual-review-status') current.polls++;
    },
    async exercise(page, current, file) {
      current.rescans = current.cancels = 0;
      current.visualStarts = current.filled = current.followups = current.inspected = 0;
      await page.waitForLoadState('networkidle');
      const job = page.getByRole('button', {name:'Show details for Fictional opening at Example', exact:true});
      await job.click();
      await page.getByRole('button', {name:'Open application preparation', exact:true}).click();
      const selected = page.locator('#application-job');
      assert.equal(await selected.getAttribute('data-job-id'), 'grouped-ui');
      await page.screenshot({path:file('selected.png')});
      await selected.getByRole('button', {name:'Inspect form', exact:true}).click();
      const panel = page.locator('#form-preview');
      const fill = panel.getByRole('button', {name:'Fill reviewed fields', exact:true});
      await Promise.race([interrupted.promise.then(() => { throw Error('Inspection controller stopped'); }),
        fill.waitFor({timeout: 1500000})]);
      assert.equal(current.inspected, 1);
      assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-inspection')), null);
      const review = panel.locator('.form-session-content');
      const original = await review.elementHandle();
      const session = await review.getAttribute('data-session-id');
      assert.ok(session);
      async function switchReview() {
        const toggle = review.locator('.field-selection input[type="checkbox"]:checked').first();
        const checked = await toggle.elementHandle();
        await checked.uncheck();
        await page.getByRole('button', {name:'Show details for Product designer at Studio Example', exact:true}).click();
        await page.getByRole('button', {name:'Open application preparation', exact:true}).click();
        assert.equal(await selected.getAttribute('data-job-id'), 'second-ui');
        assert.ok(await review.isHidden());
        assert.ok(await review.evaluate(node => node.inert));
        assert.ok(await fill.isHidden());
        assert.equal(current.filled, 0);
        const resume = panel.getByRole('button', {name:'Return to Fictional opening at Example', exact:true});
        await resume.scrollIntoViewIfNeeded();
        await page.screenshot({path:file('switched.png')});
        await resume.click();
        await fill.waitFor();
        assert.equal(await selected.getAttribute('data-job-id'), 'grouped-ui');
        assert.equal(await review.getAttribute('data-session-id'), session);
        assert.ok(await review.evaluate((node, before) => node === before && !node.inert, original));
        assert.equal(await checked.isChecked(), false);
        await checked.check();
        assert.equal(current.inspected, 1);
        current.switched = true;
      }
      const {career, duringHistory} = await seed;
      if (duringHistory) await switchReview();
      if (career) {
        const history = review.locator('.history-mapping');
        await history.locator('summary').first().click();
        await history.getByRole('button', {name:'Suggest history answers for blank fields'}).click();
        if (duringHistory) {
          const editor = review.locator('label.manual-answer').filter({hasText:'Institution'}).getByRole('textbox');
          await editor.fill('Local edit');
          const warning = history.getByText(/^The form changed. Inspect the form again/);
          await Promise.race([interrupted.promise.then(() => { throw Error('History controller stopped'); }),
            warning.waitFor({timeout:610000})]);
          assert.equal(await editor.inputValue(), 'Local edit');
          assert.ok(await fill.isDisabled());
          assert.ok(await panel.getByRole('button',{name:'Inspect current page',exact:true}).isEnabled());
          assert.equal(await history.locator('.history-proposal').count(), 0);
          assert.equal(current.filled + current.visualStarts + current.followups + current.polls, 0);
          assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-history-advice')), null);
          current.careerStop = current.preservedEdit = true;
          await warning.scrollIntoViewIfNeeded();
          await page.screenshot({path:file('career-stop.png')});
          await panel.getByRole('button',{name:'Inspect current page',exact:true}).click();
          const difference = panel.locator('#form-rescan-difference');
          await Promise.race([interrupted.promise.then(() => { throw Error('Reinspection stopped'); }),
            difference.waitFor({timeout:610000})]);
          assert.match(await difference.innerText(),/2 new or changed fields\. 2 earlier fields no longer match/);
          assert.notEqual(await review.getAttribute('data-session-id'),session);
          assert.equal(await original.evaluate(node=>node.isConnected),false);
          await panel.getByText('Your edits from the previous inspection',{exact:true}).click();
          assert.equal(await panel.locator('.earlier-answer').innerText(),'Local edit');
          assert.equal(await editor.inputValue(),'');
          assert.equal(await history.locator('.history-proposal').count(),0);
          assert.equal(await review.locator('.field-selection input[type="checkbox"]').count(),1);
          assert.equal(await review.locator('.field-selection input:checked').count(),0);
          assert.equal(await page.evaluate(()=>sessionStorage.getItem('waypoint-form-navigation')),null);
          assert.ok(await fill.isEnabled());
          assert.equal(current.filled + current.visualStarts + current.followups + current.polls,0);
          await difference.scrollIntoViewIfNeeded();
          await page.screenshot({path:file('career-reinspection.png')});
          current.reinspected = true;
          await history.locator('summary').first().click();
          await history.getByRole('button', {name:'Suggest history answers for blank fields'}).click();
        }
        const apply = history.getByRole('button', {name:'Use selected suggestions'});
        await Promise.race([interrupted.promise.then(() => { throw Error('History controller stopped'); }),
          apply.waitFor({timeout:610000})]);
        const proposed = history.locator('.history-proposal input');
        assert.equal(await proposed.count(), 5);
        assert.equal(await history.locator('.history-proposal input:checked').count(), 0);
        assert.ok(await apply.isDisabled());
        const all = history.getByLabel('Select all shown suggestions');
        await proposed.first().check();
        assert.ok(await all.evaluate(el => el.indeterminate));
        assert.equal(await history.locator('.history-selection-count').innerText(), '1 of 5 selected');
        await all.check();
        assert.equal(await history.locator('.history-selection-count').innerText(), '5 of 5 selected');
        assert.ok(await apply.isEnabled());
        current.careerLayout = await history.evaluate(root => {
          const rows = [...root.querySelectorAll('.history-proposal')];
          const bounds = root.getBoundingClientRect();
          return {width: innerWidth, fits: bounds.left >= 0 && bounds.right <= innerWidth &&
            root.scrollWidth <= root.clientWidth + 1 &&
            rows.every(row => row.scrollWidth <= row.clientWidth + 1 &&
              row.querySelector('input').getBoundingClientRect().right <=
                row.querySelector('.history-proposal-label').getBoundingClientRect().left)};
        });
        assert.ok(current.careerLayout.fits);
        assert.equal(await history.locator('.history-proposal input:checked').count(), 5);
        await history.locator('.history-proposals').scrollIntoViewIfNeeded();
        await page.screenshot({path:file('career.png')});
        await apply.click();
        await page.waitForFunction(() => document.querySelectorAll('.history-proposal input:disabled').length === 5);
        assert.equal(current.filled, 0);
        current.historyReviewed = true;
        if (duringHistory) {
          current.editorLinks = await review.locator('label.manual-answer input').evaluateAll(inputs =>
            inputs.filter(input=>input._historySource).map(input=>({
              label:input.getAttribute('aria-label'),value:input.value,history_source:input._historySource
            })));
          assert.equal(current.editorLinks.length,5);
          assert.equal(await panel.locator('.earlier-answer').innerText(),'Local edit');
          assert.equal(await review.locator('.field-selection input:checked').count(),0);
          assert.equal(current.filled + current.visualStarts + current.followups + current.polls,0);
          current.settled = true;
          return;
        }
      }
      await switchReview();
      await fill.scrollIntoViewIfNeeded();
      await page.screenshot({path:file('review.png')});
      await fill.click();
      if ((await seed).replaceCareer) {
        const warning = panel.getByText(/^The form changed. Choose “Inspect current page”/);
        await warning.scrollIntoViewIfNeeded();
        await page.waitForLoadState('networkidle');
        assert.equal(current.conflict, 'form_changed');
        assert.equal(await panel.getByText(/^Filling fields/).count(), 0);
        assert.equal(current.filled, 1);
        assert.equal(current.visualStarts + current.followups + current.polls, 0);
        assert.ok(await fill.isDisabled());
        assert.ok(await warning.isVisible());
        current.careerStop = current.settled = true;
        await page.screenshot({path:file('career-stop.png')});
        return;
      }
      if ((await seed).stale) {
        const warning = panel.getByText(/^No fields were filled\. The saved job changed\./);
        await warning.scrollIntoViewIfNeeded();
        await page.waitForLoadState('networkidle');
        assert.equal(current.conflict, 'listing_changed');
        assert.equal(current.filled, 1);
        assert.equal(current.followups, 0);
        assert.equal(current.polls, 0);
        assert.ok(await fill.isDisabled());
        assert.ok(await warning.isVisible());
        current.listingStop = current.settled = true;
        await page.screenshot({path:file('stale.png')});
        return;
      }
      const {addition, stopRescan, transitions, redraw, recover} = await seed;
      let prior = original;
      const sessions = new Set([session]);
      for (let step = 1; step <= transitions; step++) {
        const stopped = interrupted.promise.then(() => { throw Error('Rescan controller stopped'); });
        const progress = page.locator('#form-inspection-progress');
        const cancel = progress.getByRole('button', {name:'Stop page review', exact:true});
        await Promise.race([stopped, cancel.waitFor({timeout:90000})]);
        assert.equal(current.filled, step);
        assert.equal(current.rescans, step);
        assert.equal(current.visualStarts,0);
        assert.ok(await review.isHidden());
        assert.match(await progress.innerText(), /Checking the updated form/);
        await page.screenshot({path:file(step === 1 ? 'rescanning.png' : 'rescanning-again.png')});
        if (stopRescan) {
          // A real running status is required after the native first-token marker.
          const observed = page.waitForResponse(async response => {
            if (!response.url().endsWith('/api/form/open-link-status') ||
                !fs.existsSync(file('rescan.started'))) return false;
            const body = await response.json();
            return body.status === 'running' && !body.stopping;
          }, {timeout:360000});
          await Promise.race([stopped, observed]);
          const terminal = page.waitForResponse(async response =>
            response.url().endsWith('/api/form/open-link-status') &&
            (await response.json()).status === 'failed', {timeout:90000});
          await cancel.click();
          const response = await Promise.race([stopped, terminal]);
          assert.equal((await response.json()).error, 'Form inspection was stopped');
          await cancel.waitFor({state:'hidden'});
          assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-navigation')), null);
          await panel.getByText(/^This review is no longer open/).waitFor();
          assert.ok(await panel.locator('.session-live').isHidden());
          assert.ok(await panel.locator('.session-estimate').isHidden());
          await page.screenshot({path:file('cancelled.png')});
          await page.reload({waitUntil:'networkidle'});
          assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-navigation')), null);
          assert.equal(current.inspected,1);
          assert.equal(current.filled,1);
          assert.equal(current.visualStarts,0);
          assert.equal(current.cancels,1);
          assert.equal(current.rescans,1);
          assert.ok(await cancel.isHidden());
          assert.ok(await fill.isHidden());
          assert.ok(await page.getByRole('button',{name:'Resume current review',exact:true}).isHidden());
          current.cancelledReopened = current.settled = true;
          await page.screenshot({path:file('reopened.png')});
          return;
        }
        if (redraw === step) {
          const stale = review.locator('#form-review-stale');
          await Promise.race([stopped, stale.waitFor({timeout:1500000})]);
          assert.equal(await prior.evaluate(node => node.isConnected),false);
          assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-navigation')),null);
          assert.equal(current.filled,step);
          assert.equal(current.visualStarts,0);
          assert.equal(await review.locator('input,textarea,select').count(),0);
          assert.equal(await review.locator('img.form-screenshot').count(),1);
          assert.deepEqual(await review.locator('button').allTextContents(),
            ['Inspect current page','Close review session']);
          assert.equal(await fill.count(),0);
          assert.ok(!sessions.has(await review.getAttribute('data-session-id')));
          assert.equal(await panel.locator('#form-rescan-difference').count(),0);
          assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),true);
          await stale.evaluate(node => node.closest('fieldset').scrollIntoView({block:'start',behavior:'instant'}));
          current.blockedAt = step;
          await page.screenshot({path:file('blocked.png')});
          if (!recover) {
            current.settled = true;
            return;
          }
          assert.equal(step,1);
          sessions.add(await review.getAttribute('data-session-id'));
          prior = await review.elementHandle();
          current.reinspecting = true;
          await review.getByRole('button',{name:'Inspect current page',exact:true}).click();
          await Promise.race([stopped, fill.waitFor({timeout:1500000})]);
          assert.equal(current.reinspecting,false);
          assert.equal(current.filled,1);
          assert.equal(current.visualStarts,0);
          const choices = review.locator('.field-selection input[type="checkbox"]');
          assert.equal(await choices.count(),2);
          assert.equal(await review.locator('.field-selection input:checked').count(),0);
          const city = review.locator('.field-selection').filter({hasText:'Current residence — City'});
          await city.scrollIntoViewIfNeeded();
          await page.screenshot({path:file('reinspected.png')});
          await city.locator('input[type="checkbox"]').check();
          assert.equal(await review.locator('.field-selection input:checked').count(),1);
          current.reselected = true;
        }
        if (!(recover && step === redraw)) {
          await Promise.race([stopped, panel.locator('#form-rescan-difference').waitFor({timeout:1500000})]);
        }
        assert.equal(current.filled, step);
        const next = await review.getAttribute('data-session-id');
        assert.ok(next && !sessions.has(next));
        sessions.add(next);
        assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-navigation')), null);
        assert.equal(await prior.evaluate(node => node.isConnected),false);
        prior = await review.elementHandle();
        await fill.waitFor();
        if (step < transitions) {
          const country = review.locator('.field-selection').filter({hasText:'Current residence — Country'})
            .locator('input[type="checkbox"]');
          assert.equal(await country.count(), 1);
          if (!recover) {
            assert.equal(await country.isChecked(), true);
            await country.uncheck();
          }
          assert.equal(await country.isChecked(), false);
        }
        await fill.scrollIntoViewIfNeeded();
        await page.screenshot({path:file(step < transitions ? 'middle.png' : 'expanded.png')});
        current.expanded = true;
        await fill.click();
      }
      // Wait for a real running receipt. Never synthesize a stop from the driver.
      const {stopCloseups, exitCloseup} = await seed;
      if (stopCloseups) {
        const response = await Promise.race([
          interrupted.promise.then(() => { throw Error('Review controller stopped'); }),
          page.waitForResponse(async response => {
            if (new URL(response.url()).pathname !== '/api/form/visual-review-status') return false;
            const body = await response.json();
            return body.status === 'running' && body.session_id === session && !!body.target_selector;
          }, {timeout: 360000})
        ]);
        assert.equal(response.status(), 200);
        const stop = panel.getByRole('button', {name:'Stop remaining close-ups'});
        await stop.click();
        assert.ok(await stop.isDisabled());
        await page.screenshot({path:file('stopping.png')});
      }
      // All subsequent operations must be scheduled by the workspace.
      await Promise.race([interrupted.promise.then(() => { throw Error('Review controller stopped'); }),
        page.waitForFunction(() => {
        const root = document.querySelector('#form-preview');
        const visual = [...root.querySelectorAll('button')]
          .find(button => button.textContent === 'Inspect visible fields with local vision');
        const stop = root.querySelector('.visual-followups button');
        if (!visual || visual.disabled || sessionStorage.getItem('waypoint-form-vision')) return false;
        if (stop) return stop.disabled;
        return root.innerText.includes('The final rechecks are sequential') ||
          /Visual review incomplete:|Fill did not complete|Automatic visual review paused/i.test(root.innerText);
      }, null, {timeout: 1500000, polling: 300})]);
      assert.equal(await panel.getByText(/^Fill did not complete/).count(), 0,
        'A successful fill must not enter error recovery');
      assert.equal(await review.locator('img.form-screenshot[alt="Application form screenshot"]').count(), 1);
      const details = panel.locator('.visual-followup-field');
      current.matches = await panel.getByText(/^Matched the reviewed answer at inspection:/).count();
      current.pageMatches = await panel.getByText(/: transcription and live value match reviewed answer/).count();
      assert.equal(await panel.locator('.visual-field-match').count(), current.matches + current.pageMatches);
      if (current.followups) {
        assert.ok(await panel.getByRole('button', {name:'Stop remaining close-ups'}).isHidden());
        assert.equal(await details.getByText('This close-up checks only the selected field.', {exact:true}).count(),
          current.followups);
      }
      if (exitCloseup) {
        const warning = panel.getByText(/^Visual review incomplete: Strata response missing or incomplete/);
        await warning.scrollIntoViewIfNeeded();
        assert.ok(await warning.isVisible());
        assert.equal(current.matches + current.pageMatches, 0);
        await panel.getByText('0 of 2 close-ups checked · 0 matched at inspection · 2 not checked.', {exact:true}).waitFor();
        await page.screenshot({path:file('failed-reading.png')});
      } else if ((await seed).swap) {
        const warning = panel.getByText(/^Visual review incomplete: The form changed during review/);
        await warning.scrollIntoViewIfNeeded();
        assert.ok(await warning.isVisible());
        assert.equal(current.matches + current.pageMatches, 0);
        if (current.followups) {
          assert.equal(current.followups, 1);
          await panel.getByText('Follow-up stopped. Remaining fields need manual review.', {exact:true}).waitFor();
        }
        current.identityStop = true;
      } else if (current.followups) {
        assert.equal(await details.count(), current.followups);
        assert.equal(current.matches, current.followups);
        await details.last().scrollIntoViewIfNeeded();
      } else {
        assert.equal(current.pageMatches, career ? 6 : addition ? 3 : 2);
        await panel.getByText('The final rechecks are sequential', {exact:false}).scrollIntoViewIfNeeded();
      }
      assert.equal(current.filled, transitions + 1);
      const entry = career ? /^At entry, 6 fields were filled\./
        : transitions === 2 ? /^At entry, 1 field was filled and 2 fields already matched\./
        : addition ? /^At entry, 2 fields were filled and 1 field already matched\./
        : /^At entry, 2 fields were filled\./;
      assert.equal(await panel.getByText(entry).count(), 1);
      assert.equal(await panel.getByText(/^Verified 2 fields/).count(), 0);
      assert.ok(current.polls);
      current.settled = true;
      if (stopCloseups) {
        await panel.getByText('Stop recorded in the application history.', {exact:true}).waitFor();
        await panel.getByText('1 of 2 close-ups checked · 1 matched at inspection · 1 not checked.', {exact:true}).waitFor();
        await panel.getByText('Follow-up stopped. Remaining fields need manual review.', {exact:true}).scrollIntoViewIfNeeded();
        await page.screenshot({path:file('stopped.png')});
        assert.equal(current.stops, 1);
        assert.equal(current.matches, 1);
        assert.equal(current.pageMatches, 0);
      }
      if (stopCloseups || exitCloseup) {
        assert.equal(current.stops, Number(stopCloseups));
        const polls = current.polls;
        await page.reload({waitUntil:'networkidle'});
        await page.getByRole('button',{name:'Resume current review',exact:true}).waitFor();
        assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-vision')), null);
        assert.equal(current.visualStarts, 2);
        assert.equal(current.followups, 1);
        assert.equal(current.inspected, 1);
        assert.equal(current.filled, 1);
        assert.equal(current.polls, polls);
        if (exitCloseup) current.workerExitReopened = true;
        else current.stoppedAndReopened = true;
        await page.screenshot({path:file('reopened.png')});
      } else {
        await page.screenshot({path:file('verified.png')});
      }
    },
    close() {
      process.stdout.write('{"done":true}\n');
      lines.close();
      process.stdin.pause();
    },
  };
}

module.exports = {contactsBridge};
