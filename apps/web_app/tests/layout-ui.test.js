const assert = require('node:assert/strict');
const { readSizes, splitSize, readDisplay, matchesSetting, listView } = require('../web/layout.js');
const saved = (value) => ({ getItem: () => value });

assert.deepEqual(readSizes(saved('{"jobs":0.7,"library":0.4,"review":0.6}')), {
  jobs: 0.7,
  library: 0.4,
  review: 0.6,
});
for (const raw of ['{', 'null', 'x'.repeat(257), '{"jobs":null,"review":"0.7","library":3}']) {
  assert.deepEqual(readSizes(saved(raw)), { jobs: 0.32, library: 0.44, review: 0.5 });
}
assert.deepEqual(
  readSizes({
    getItem() {
      throw Error('Browser storage denied');
    },
  }),
  { jobs: 0.32, library: 0.44, review: 0.5 },
);
assert.equal(splitSize(700, 0.5, 280, 420), null);
assert.equal(splitSize(NaN, 0.5, 280, 420), null);
assert.equal(splitSize(1000, Infinity, 280, 420), null);
for (const width of [710, 850, 1024, 1440, 2560, 3840]) {
  for (const ratio of [-2, 0, 0.2, 0.5, 0.9, 2]) {
    const first = splitSize(width, ratio, 280, 420);
    assert.ok(first >= 280 && first >= (width - 10) * 0.15);
    assert.ok(width - 10 - first >= 420);
    assert.ok(first <= (width - 10) * 0.85);
  }
}
console.log('Pane sizes preserve both minimums, maximum proportions and safe tab preferences.');

const reading = {typeface:'system',leading:'regular',measure:'full',tracking:'regular',paper:'plain'};
const panels = {columns:'auto',height:'regular',marks:'tint',printsize:'inherit',weight:'regular',words:'regular'};
const defaults = {tabs:"raised",rail:false,fade:false,cards:true,toolicons:true,pinlist:false, ...reading, ...panels, highlight:true, foldsame:false, foldempty:false, sites:true, icons:true,contrast:false,hints:true,reveals:true,press:true,titles:false,stripes:false,outline:false, stackchecks:false, checkutc:false, clock24:false, markchecks:true, listingtools:false, formtools:false, copytools:false, duplicatetools:false, boldcompany:false, stacked:false, dividers:true, remote:true, lastseen:false, density: 'standard', motion: 'system', accent:'forest', text:'default', scores:true, availability:true, stages:true, source:false, posted:false, seen:false };
assert.deepEqual(readDisplay(saved('{"density":"compact","motion":"reduced"}')), {
  ...defaults, density: 'compact',
  motion: 'reduced',
});
for (const raw of ['null', '{', '{"density":"invalid","motion":true}', 'x'.repeat(129)])
  assert.deepEqual(readDisplay(saved(raw)), defaults);

const custom = {tabs:"underlined",rail:true,fade:true,cards:false,toolicons:false,pinlist:true,columns:'stack',height:'tall',marks:'line',printsize:'larger',weight:'bold',words:'wide',highlight:false, foldsame:true, foldempty:true, sites:false, icons:false,contrast:true,hints:false,reveals:false,press:false,titles:true,stripes:true,outline:true,stackchecks:true, checkutc:true, clock24:true, markchecks:false, listingtools:true, formtools:true, copytools:true, duplicatetools:true, boldcompany:true, stacked:true, dividers:false, remote:false, lastseen:true, typeface:'mono',leading:'wide',measure:'medium',tracking:'open',paper:'warm',density:'relaxed',motion:'smooth',accent:'plum',text:'larger',scores:false,availability:false,stages:false,source:true,posted:true,seen:true};
assert.deepEqual(readDisplay(saved('{"source":1,"posted":"true","seen":true}')), {...defaults,seen:true});
assert.deepEqual(readDisplay(saved(JSON.stringify(custom))),custom);
assert.deepEqual(readDisplay(saved('{"scores":"false","text":"small","accent":"red","ignored":1}')),defaults);
assert.deepEqual(readDisplay(saved(JSON.stringify({...custom,extra:'x'.repeat(256)}))),defaults);

assert.deepEqual(readDisplay(saved('{"paper":"url","leading":5,"measure":"narrow"}')), {...defaults,measure:'narrow'});
assert(matchesSetting('google gmail sign in password','  Sign-In   GMAIL '));
assert(matchesSetting('font spacing',''));
assert(!matchesSetting('font spacing','font folder'));
assert(!matchesSetting('font spacing','[.*]'));

assert.deepEqual(readDisplay(saved('{"columns":"forced","weight":600,"height":-1,"words":true,"marks":"hidden"}')), defaults);
assert.equal(listView('__proto__'), null);
for (const [view, shown] of Object.entries({
  standard: ['availability', 'remote', 'scores', 'stages'],
  overview: ['remote', 'stages'],
  compare: ['availability', 'remote', 'scores', 'source', 'stages'],
  dates: ['availability', 'lastseen', 'posted', 'seen'],
})) {
  const values = listView(view);
  assert.deepEqual(Object.keys(values).filter(key => values[key]).sort(), shown);
  assert.equal(Object.keys(values).length, 8);
  assert.equal(values.duplicatetools, undefined);
  const updated = { ...custom, ...values };
  assert.deepEqual(readDisplay(saved(JSON.stringify(updated))), updated);
}
assert.deepEqual(readDisplay(saved('{"hints":"no","reveals":1,"press":null}')), defaults);
assert.deepEqual(readDisplay(saved('{"hints":false,"press":false}')), {...defaults, hints:false, press:false});
assert.deepEqual(readDisplay(saved(' '.repeat(1024) + JSON.stringify(custom))), defaults);
