const assert = require('node:assert/strict');
const { install, viewForHash } = require('../web/workspace-navigation.js');

const targets = ['job-details', 'profile', 'qualifications', 'preferences', 'documents', 'applications', 'settings']
  .map(name => `${name}-section`);
const visits = [];
const rootEvents = {};
const hash = { hash: '#documents-section' };
const makeLink = id => ({
  hash: `#${id}`,
  addEventListener(_type, onClick) { this.click = onClick; },
  setAttribute(name, value) { this[name] = value; },
  removeAttribute(name) { delete this[name]; },
  scrollIntoView() {},
});
const links = targets.filter(id => id !== 'qualifications-section' && id !== 'preferences-section').map(makeLink);
const regions = Object.fromEntries([...targets, 'profile-heading', 'workspace-pane', 'jobs-pane', 'jump-to-workspace', 'jump-to-jobs'].map(id => [id, {
  addEventListener(_type, onClick) { this.click = onClick; },
  scrollIntoView(options) { visits.push([id, 'scroll', options.behavior, options.block]); },
  focus(options) { visits.push([id, 'focus', options.preventScroll]); },
}]));
const pane = regions['workspace-pane'];
pane.dataset = {};
pane.querySelectorAll = () => links;
let stacked = false;
const nav = install({
  matchMedia: () => ({ matches: stacked }),
  document: { getElementById: id => regions[id] },
  history: {
    replaceState(_state, _title, target) { hash.hash = target; visits.push(['replace', target]); },
    pushState(_state, _title, target) { hash.hash = target; visits.push(['push', target]); },
  },
  location: hash,
  addEventListener(event, callback) { rootEvents[event] = callback; },
});

assert.equal(pane.dataset.view, 'documents');
assert.equal(links.find(link => link.hash === '#documents-section')['aria-current'], 'location');
assert.equal(regions['job-details-section'].hidden, true);
for (const key of ['#local-tools', '#settings-email', '#settings-storage']) assert.equal(viewForHash(key), 'settings');
for (const key of ['#profile-section', '#qualifications-section', '#preferences-section']) assert.equal(viewForHash(key), 'profile');
assert.equal(viewForHash(''), 'job');
assert.equal(viewForHash('#unrecognized'), 'job');

pane.scrollTop = 500;
nav.show('settings');
assert.equal(pane.scrollTop, 0);
assert.equal(regions['settings-section'].hidden, false);
assert.deepEqual(visits.pop(), ['replace', '#settings-section']);
pane.scrollTop = 140;
nav.show('settings');
assert.equal(pane.scrollTop, 140);
nav.show('__proto__');
assert.equal(pane.dataset.view, 'settings');

const jobLink = links.find(link => link.hash === '#job-details-section');
let prevented = false;
const navigate = link => link.click({ currentTarget: link, preventDefault() { prevented = true; } });
jobLink.click({ currentTarget: jobLink, ctrlKey: true, preventDefault() { throw Error('A modified click must keep its default behavior'); } });
assert.equal(pane.dataset.view, 'settings');
navigate(jobLink);
assert.equal(prevented, true);
assert.equal(pane.dataset.view, 'job');
assert.equal(regions['job-details-section'].hidden, false);
assert.equal(links.filter(link => link['aria-current']).length, 1);
assert.deepEqual(visits.pop(), ['push', '#job-details-section']);

hash.hash = '#settings-storage';
rootEvents.hashchange();
assert.equal(pane.dataset.view, 'settings');
assert.equal(hash.hash, '#settings-storage');
navigate(links.find(link => link.hash === '#profile-section'));
assert.equal(pane.dataset.view, 'profile');
assert.equal(regions['profile-heading'].hidden, false);
assert.equal(regions['qualifications-section'].hidden, false);
assert.equal(regions['preferences-section'].hidden, false);
assert.deepEqual(visits.splice(0), [['push', '#profile-section']]);

regions['jump-to-workspace'].click();
regions['jump-to-jobs'].click();
nav.focusRegion('settings-email');
assert.deepEqual(visits, [
  ['workspace-pane', 'scroll', 'instant', 'start'], ['workspace-pane', 'focus', true],
  ['jobs-pane', 'scroll', 'instant', 'start'], ['jobs-pane', 'focus', true],
]);
visits.length = 0;
stacked = true;
navigate(links.find(link => link.hash === '#documents-section'));
assert.deepEqual(visits.pop(), ['workspace-pane', 'scroll', 'instant', 'start']);
assert.equal(pane.dataset.view, 'documents');
console.log('Workspace navigation, links, history, scroll and region focus checks passed.');
