// Independent geometry checks for the same read-only query used by CdpDriver.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

async function checkContacts(browser, file, result) {
  const fixtures = path.join(__dirname, '../tests/fictional-form-vision');
  const source = fs.readFileSync(path.join(__dirname,
    '../../../crates/waypoint_browser/src/field_label_context.js'), 'utf8');
  const context = await browser.newContext({viewport:{width:960,height:720}, serviceWorkers:'block'});
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(7500);
    page.on('pageerror', error => result.errors.push(error.name));
    page.on('console', message => {
      if (['error','warning'].includes(message.type())) result.errors.push(message.type());
    });
    await page.route('**/*', route => {
      result.errors.push('Unexpected request');
      return route.abort();
    });
    for (const id of ['contact-sections','contact-regions']) {
      const fixture = fs.readFileSync(path.join(fixtures, id + '.html'), 'utf8');
      await page.setContent('<!doctype html><meta charset="utf-8"><style>' +
        'body{font:18px Arial;margin:32px;width:650px} label,input{display:block;margin:8px 0}' +
        'input{width:440px;padding:8px;font:18px Arial}</style>' + fixture);
      await page.evaluate('window.waypointFieldLabelContext = (' + source + '); void 0');
      await page.screenshot({path:file(id + '.png')});
      const rows = await page.locator('input').evaluateAll(fields => fields.map(field => {
        const inspect = (mode = 'recorded') => window.waypointFieldLabelContext.call(field, false, true, mode);
        const owner = field.closest('section,[role=region]');
        const heading = owner.querySelector('h2,h3');
        const query = inspect();
        const matches = (box, node) => {
          if (!box || !node) return false;
          const [left,top,right,,,bottom] = query.bounds;
          const x = left + (right-left)*(box[0]+box[2])/2;
          const y = top + (bottom-top)*(box[1]+box[3])/2;
          return node.contains(document.elementFromPoint(x,y));
        };
        return {
          selector:'#' + field.id,
          caption:query?.section_focus?.length === 1 && matches(query.section_focus[0], heading)
            && query.section_text?.length === 1 && query.section_text[0] === heading.innerText,
          label:matches(query?.label_focus, field.labels[0]), control:matches(query?.focus, field),
          stable:JSON.stringify(query) === JSON.stringify(inspect())
            && JSON.stringify(query) === JSON.stringify(inspect('native')),
        };
      }));
      result.cases.push({id, rows});
    }
    const checks = await page.evaluate(() => {
      const heading = document.querySelector('h3');
      const field = document.querySelector('input');
      const eligible = () => Boolean(window.waypointFieldLabelContext.call(field, false, true, 'recorded')
        ?.section_focus?.length);
      heading.style.visibility = 'hidden';
      const hidden = eligible();
      heading.style.visibility = '';
      const copy = heading.cloneNode(true);
      heading.after(copy);
      const ambiguous = eligible();
      copy.remove();
      heading.id = 'changed';
      const missing = eligible();
      return {hidden, ambiguous, missing};
    });
    result.invalid = checks;
    assert.deepEqual(checks, {hidden:false, ambiguous:false, missing:false});
    for (const entry of result.cases) {
      assert.equal(entry.rows.length, 4);
      assert.ok(entry.rows.every(r => r.caption && r.label && r.control && r.stable),
        'Missing or misplaced section, label or control in ' + entry.id);
    }
  } finally {await context.close();}
}

module.exports = {checkContacts};
