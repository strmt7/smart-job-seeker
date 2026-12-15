// Bridge the rendered application to the isolated, synthetic ReviewSession.
// The controller admits one reviewed fill and the read-only capture routes.
'use strict';
const assert = require('node:assert/strict');
const {createInterface} = require('node:readline');

function contactsBridge() {
  const lines = createInterface({input: process.stdin, crlfDelay: Infinity});
  const messages = lines[Symbol.asyncIterator]();
  const read = async () => {
    const {value, done} = await messages.next();
    assert.ok(!done && value.length < 8 * 1024 * 1024, 'Incomplete workspace frame');
    return JSON.parse(value);
  };
  let busy = false;
  const seed = read();
  const allowed = new Set(['/api/form/fill','/api/form/visual-focus',
    '/api/form/visual-review-start','/api/form/visual-review-status']);
  return {
    async dispatch(route, path, current) {
      assert.ok(allowed.has(path), 'Unexpected form operation');
      assert.ok(!busy, 'Concurrent workspace requests');
      busy = true;
      try {
        const body = route.request().postDataJSON();
        assert.equal(body.session_id, (await seed).result.session_id);
        if (path === '/api/form/fill') {
          assert.equal(body.reviewed, true);
          assert.equal(++current.filled, 1);
        }
        if (path === '/api/form/visual-focus') current.followups++;
        process.stdout.write(JSON.stringify({path, body}) + '\n');
        const json = await read();
        if (path.endsWith('-status')) current.polls++;
        await route.fulfill({json});
      } finally {busy = false;}
    },
    async exercise(page, current, file) {
      current.filled = 0;
      current.followups = 0;
      await page.waitForLoadState('networkidle');
      await page.evaluate(({job, result, context}) => {
        window.showFormPreview(job, result, null, context);
      }, await seed);
      const panel = page.locator('#form-preview');
      const fill = panel.getByRole('button', {name:'Fill reviewed fields', exact:true});
      await fill.waitFor();
      await fill.scrollIntoViewIfNeeded();
      await page.screenshot({path:file('review.png')});
      await fill.click();
      // All subsequent operations must be scheduled by the workspace.
      await page.waitForFunction(() => {
        const root = document.querySelector('#form-preview');
        const visual = [...root.querySelectorAll('button')]
          .find(button => button.textContent === 'Inspect visible fields with local vision');
        const stop = root.querySelector('.visual-followups button');
        if (!visual || visual.disabled || sessionStorage.getItem('waypoint-form-vision')) return false;
        if (stop) return stop.disabled;
        return root.innerText.includes('The final rechecks are sequential') ||
          /Visual review incomplete:|Fill did not complete|Automatic visual review paused/i.test(root.innerText);
      }, null, {timeout: 1500000, polling: 300});
      const details = panel.locator('.visual-followup-field');
      current.matches = await panel.getByText(/^Matched the reviewed answer at inspection:/).count();
      current.pageMatches = await panel.getByText(/: transcription and live value match reviewed answer/).count();
      if (await details.count()) await details.last().scrollIntoViewIfNeeded();
      else await panel.getByText('The final rechecks are sequential', {exact:false}).scrollIntoViewIfNeeded();
      if (current.followups) {
        assert.equal(await details.count(), current.followups);
        assert.equal(current.matches, current.followups);
      } else {
        assert.equal(current.pageMatches, 2);
      }
      assert.equal(current.filled, 1);
      assert.ok(current.polls);
      current.settled = true;
      await page.screenshot({path:file('verified.png')});
    },
    close() {
      process.stdout.write('{"done":true}\n');
      lines.close();
      process.stdin.pause();
    },
  };
}

module.exports = {contactsBridge};
