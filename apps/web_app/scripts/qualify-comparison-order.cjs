'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Render the shipped toolbar and summaries with a fictional response.
// No server, application state, decision controls or browser network access.
async function checkOrder(browser, file, result) {
  const asset = name => fs.readFileSync(path.join(__dirname, '../web', name), 'utf8');
  const source = asset('app.js');
  const html = asset('index.html');
  const views = html.match(/<details id="quick-view">[\s\S]*?<a id="pinned-list-options"[^>]*>[\s\S]*?<\/a>/);
  assert.ok(views && views[0].includes('id="quick-undo"'));
  const settings = html.match(/<section id="settings-list"[^>]*hidden>([\s\S]*?)<\/section>/);
  // Layout binds the view menu and all four reset sections as a unit.
  const siblings = html.match(/<section id="settings-(?:interface|comparison|reading)"[^>]*>[\s\S]*?<\/section>/g);
  assert.equal(siblings?.length,3);
  assert.ok(settings && settings[1].includes('id="display-checkutc"') && settings[1].includes('id="reset-list"'));
  const functions = ['listingSourceName', 'duplicateBoardEvidence', 'duplicateReviewItem', 'duplicateReview',
    'linkCheckSummary', 'showLinkChecks'];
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
      '</style><section id="comparisons" style="max-width:620px;margin:auto;padding:16px"></section>' +
      '<section class="link-checks" style="max-width:620px;margin-inline:auto;padding:16px"></section>' +
      '<div id="workspace-pane" hidden>' + views[0] + siblings.join('') + '</div>' +
      '<div class="settings-content" style="max-width:620px;margin:auto;padding:16px">' +
      '<section id="settings-list">' + settings[1] + '</section></div><script>' + asset('layout.js') + '</script>' +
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
      document.querySelector('#comparisons').append(duplicateReview({id:'main',title:'Sr. C++ Developer 2'},true));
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
        await page.locator('#comparisons').screenshot({path:file(width + '-order.png'), animations:'disabled'});
      }
      await order.click();
      assert.deepEqual(await bounds(),before);
      assert.deepEqual(await labels.allTextContents(),titles);
      result.cases.push(width);
    }
    assert.equal(await page.evaluate(() => window.reads),1);
    await page.evaluate(() => {
      showLinkChecks(document.querySelector('.link-checks'),[
        {source_route:false,checked_at:1700000000,matches_saved:true,
          finding:{kind:'http',status:410,followed:true}},
        {source_route:true,checked_at:1700000060,matches_saved:true,
          finding:{kind:'inspected',fields:8,upload:true,email_upload:'separate_forms',followed:false,redirected:false,
            sign_in:false,verification:false,obstructed:false}}
      ]);
    });
    const history = page.locator('.link-checks');
    const marker = () => history.locator('.check-review').first().evaluate(n => getComputedStyle(n).borderInlineStartWidth);
    assert.deepEqual(await history.locator('.check-outcome').allTextContents(),
      ['Application page unavailable','Email and file upload are on separate forms']);
    const stacked = () => history.locator('article').evaluateAll(items =>
      items.length === 2 && items[0].getBoundingClientRect().bottom <= items[1].getBoundingClientRect().top);
    for (const width of result.cases) {
      await page.setViewportSize({width,height:900});
      assert.equal(await stacked(), width < 552);
      assert.equal(await history.locator('.check-local:visible').count(),2);
      assert.equal(await history.locator('.check-utc:visible').count(),0);
      assert.equal(await marker(),'3px');
      assert.equal(await history.locator('.clock-default:visible').count(),2);
      if (width === 1440 || width === 320) {
        await history.screenshot({path:file(width + '-links.png')});
      }
      const jumps = page.locator('#settings-list .list-jumps button');
      assert.equal(await jumps.count(),5);
      assert.ok(await jumps.evaluateAll(buttons => buttons.every(button => {
        const range = document.createRange();
        range.selectNodeContents(button);
        return range.getClientRects().length === 1 && button.scrollWidth <= button.clientWidth + 1 &&
          document.getElementById(button.dataset.jump)?.tagName === 'H3';
      })));
      if (width === 1440 || width === 320 || width === 246) {
        await page.locator('#settings-list .list-jumps').screenshot({path:file(width + '-shortcuts.png'), animations:'disabled'});
      }
      await page.locator('[data-jump="list-checks"]').click();
      await page.locator('#list-checks:focus').waitFor();
      await page.locator('#display-stackchecks').check();
      await page.locator('#display-checkutc').check();
      await page.locator('#display-clock24').check();
      await page.locator('#display-markchecks').uncheck();
      assert.equal(await marker(),'1px');
      assert.equal(await history.locator('.clock-24:visible').count(),2);
      await page.evaluate(() => {document.documentElement.dataset.text = 'larger';});
      assert.equal(await stacked(), true);
      assert.equal(await history.locator('.check-utc:visible').count(),2);
      assert.equal(await history.locator('.check-local:visible').count(),0);
      assert.ok(await history.locator('article,time,p').evaluateAll(nodes =>
        nodes.every(n => n.scrollWidth <= n.clientWidth + 1)));
      assert.ok(await page.locator('.display-row').evaluateAll(nodes =>
        nodes.every(n => n.scrollWidth <= n.clientWidth + 1)));
      await page.locator('#reset-list').click();
      assert.equal(await marker(),'3px');
      assert.equal(await history.locator('.clock-default:visible').count(),2);
      assert.equal(await stacked(), width < 552);
      assert.equal(await history.locator('.check-local:visible').count(),2);
    }
  } finally {
    await context.close();
  }
}

module.exports = {checkOrder};
