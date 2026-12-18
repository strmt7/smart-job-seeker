const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function reviewedLinkButton(');
const code = source.slice(source.indexOf('function appendApplicationLinks('), source.indexOf('\n}', start) + 2);
const calls = [];
const context = {
  element: (tag, text) => ({tag, text, children:[], append(...items) {this.children.push(...items);}, isConnected:true, addEventListener(type, fn) { this[type] = fn; }}),
  activeReviewSession: 'original',
  startFormReview: async (path, body, job) => { calls.push({path, ...body, job}); return 'task'; },
  followFormNavigation: async task => assert.equal(task, 'task'),
  notify() {},
  recoverReviewSession: async () => { context.activeReviewSession = 'new'; }
};
vm.runInNewContext(code, context);

(async () => {
  const panel = context.element('section');
  const links = ['https://example.invalid/a','https://example.invalid/b'];
  const candidates = links.map(url => ({url, label:'Apply'}));
  context.appendApplicationLinks(panel, {session_id:'original', links, application_links:candidates, other_links:candidates}, 'job');
  assert.equal(panel.children.length, 2);
  assert.equal(panel.children[1].children[0].text, 'Apply');
  assert.equal(panel.children[1].children[1].text, links[1]);
  await panel.children[1].children[2].click();
  assert.equal(calls.shift().target, links[1]);
  context.appendApplicationLinks(panel, {session_id:'stale', links:[], application_links:candidates}, 'job');
  assert.equal(panel.children.length, 2);
  for (const other of [true, false]) {
    const link = {url:'https://example.invalid/job#step', label:'Apply now'};
    const button = context.reviewedLinkButton(link, 'original', 'job', other);
    link.label = 'Changed';
    link.url = 'https://example.invalid/another';
    await Promise.all([button.click(), button.click()]);
    assert.deepEqual(calls.splice(0), [{
      path:'/api/form/open-link-start', session_id:'original', job:'job',
      target:'https://example.invalid/job#step', reviewed_label:'Apply now',
      reviewed:true, allow_other:other
    }]);
    const missing = context.reviewedLinkButton({url:link.url}, 'original', 'job', other);
    await missing.click();
    assert.equal(calls.length, 0);
  }
  context.startFormReview = async () => { throw Error('Review changed'); };
  const button = context.reviewedLinkButton({url:'https://example.invalid/', label:'Apply'}, 'original', 'job', false);
  await button.click();
  assert.equal(button.disabled, true);
  assert.equal(context.activeReviewSession, 'new');
})().catch(error => { console.error(error); process.exitCode = 1; });
