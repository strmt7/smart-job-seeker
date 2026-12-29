'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Render the shipped toolbar and summaries with a fictional response.
// No server, application state, decision controls or browser network access.
async function checkOrder(browser, file, result) {
  const asset = name => fs.readFileSync(path.join(__dirname, '../web', name), 'utf8');
  const source = asset('app.js');
  const functions = ['listingSourceName', 'duplicateBoardEvidence', 'duplicateReviewItem', 'duplicateReview'];
  const renderer = functions.map(name => {
    const start = source.indexOf('function ' + name + '(');
    const end = source.indexOf('\n}', start);
    assert.ok(start >= 0 && end > start);
    return source.slice(start, end + 2);
  });
  renderer.unshift(source.split('\n').find(line => line.startsWith('function element(')));
  const context = await browser.newContext({serviceWorkers:'block', acceptDownloads:false});
  try {
    await context.route('**/*', route => {
      result.routes.add(route.request().resourceType());
      return route.abort();
    });
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    page.on('pageerror', e => result.errors.push(e.name));
    await page.goto('about:blank');
    await page.setContent('<!doctype html><meta charset="utf-8"><style>' + asset('style.css') +
      '</style><style>' + asset('workspace-theme.css') +
      '</style><section style="max-width:620px;margin:auto;padding:16px"></section>' +
      '<script>' + renderer.join('\n') + '</script>');
    const titles = ['Senior C# Engineer II', 'Senior C++ Engineer II – Αθήνα',
      'Senior C++ Engineer II, Graphics', 'Senior C++ Engineer 2'];
    await page.evaluate(titles => {
      window.reads = 0;
      window.duplicateReviewPair = () => element('article', 'Are these the same job?', 'duplicate-review-pair');
      window.api = async route => {
        if (route !== '/api/duplicates/review-page') throw Error('Unexpected request');
        window.reads++;
        const pairs = titles.map((title,i) => ({
          job_a:'main', job_b:String(i), status:'pending', title_overlap:[75,100,88,100][i],
          publisher_relationship:i === 1 ? 'distinct_jobs' : null,
          other:{id:String(i),title,employer:'Riverbend Studio',location:'Αθήνα',source:'greenhouse'}
        }));
        return {pairs, total:pairs.length, next_cursor:null};
      };
      document.querySelector('section').append(duplicateReview({id:'main',title:'Sr. C++ Developer 2'},true));
    }, titles);
    const labels = page.locator('.duplicate-item-info strong');
    const order = page.locator('.comparison-order');
    const toolbar = page.locator('.duplicate-tools');
    const bounds = () => toolbar.evaluate(e => [e,...e.children].map(n =>
      [n.offsetLeft,n.offsetTop,n.offsetWidth,n.offsetHeight]));
    await order.waitFor();
    assert.deepEqual(await page.locator('.duplicate-item-note').allTextContents(),['Separate records']);
    await page.locator('.duplicate-item > summary').first().click();
    for (const width of [1440,1120,920,851,768,390,320,246]) {
      await page.setViewportSize({width,height:900});
      const before = await bounds();
      await order.click();
      assert.deepEqual(await bounds(),before);
      assert.deepEqual(await labels.allTextContents(),[titles[1],titles[3],titles[2],titles[0]]);
      assert.equal(await page.locator('.duplicate-item[open] strong').textContent(),titles[0]);
      assert.ok(await page.locator('.duplicate-review,.duplicate-tools,.comparison-order,.duplicate-item > summary')
        .evaluateAll(rows => rows.every(e => e.scrollWidth <= e.clientWidth + 1)));
      if (width === 1440 || width === 320) {
        await page.locator('section').screenshot({path:file(width + '-order.png'), animations:'disabled'});
      }
      await order.click();
      assert.deepEqual(await bounds(),before);
      assert.deepEqual(await labels.allTextContents(),titles);
      result.cases.push(width);
    }
    assert.equal(await page.evaluate(() => window.reads),1);
  } finally {
    await context.close();
  }
}

module.exports = {checkOrder};
