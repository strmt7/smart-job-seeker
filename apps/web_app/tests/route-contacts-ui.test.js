const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const opened = [], requests = [], notices = [];
let current = true;
function element(tag, text = '') {
  const attributes = new Map();
  return {
    tag, text, children: [], isConnected: true,
    append(...nodes) { this.children.push(...nodes); },
    addEventListener(_event, handler) { this.handler = handler; },
    setAttribute(name, value) { attributes.set(name, value); },
    removeAttribute(name) { attributes.delete(name); },
    getAttribute(name) { return attributes.get(name) ?? null; },
  };
}
const context = {
  element,
  showEmailDraft: (...args) => opened.push(args),
  notify: notice => notices.push(notice),
  api: async (path, body) => {
    requests.push([path, {...body}]);
    return {current};
  },
};
vm.runInNewContext(source.slice(source.indexOf('function applicationCheckMatches('),
  source.indexOf('function materialArchiveNotice(')), context);
vm.runInNewContext(source.slice(source.indexOf('function applicationCheckState('),
  source.indexOf('async function followApplicationCheck(')), context);
const identity = {
  id: 'fictional', canonical_url: 'https://example.invalid/job',
  title: 'Systems engineer', requisition_id: '200', content_hash: 'old',
};
const job = {...identity, state: 'shortlisted'};
const check = {
  current: true, url: job.canonical_url, listing: identity, revision: 'a'.repeat(64),
  contacts: [
    {address: 'jobs@example.invalid', observed_on: 'application page', page_text_excerpt: 'Apply to jobs@example.invalid'},
    {address: 'access@example.invalid', observed_on: 'listing'},
  ],
};

async function run() {
  const box = context.routeContactActions(check, job);
  assert.equal(opened.length, 0);
  assert.match(box.children[0].text, /Unverified/);
  assert.equal(box.children.length, 3);
  assert.match(box.children[1].children[1].text, /Found on the application page/);
  assert.match(box.children[1].children[2].text, /Page text: Apply/);
  const button = box.children[1].children[3];
  const pending = button.handler();
  assert.equal(button.getAttribute('aria-disabled'), 'true');
  await Promise.all([pending, button.handler()]);
  assert.equal(button.getAttribute('aria-disabled'), null);
  assert.equal(requests.length, 1);
  assert.equal(requests[0][0], '/api/application-check/contact-current');
  assert.deepEqual(requests[0][1], {
    id: job.id, checked_url: check.url, source_application: false, listing_revision: check.revision,
  });
  assert.equal(opened.length, 1);
  assert.equal(opened[0][0], job);
  assert.equal(opened[0][1].suggestedRecipient, 'jobs@example.invalid');

  assert.equal(context.routeContactActions({...check,current:false}, job), null);
  assert.equal(context.routeContactActions({...check,url:'https://example.invalid/old'}, job), null);
  assert.equal(context.routeContactActions(check, {...job,title:'Technician',requisition_id:'201',content_hash:'new'}), null);
  assert.ok(context.routeContactActions(check, {...job,state:'prepared',last_seen:'100'}));
  const route = {...check, sourceRoute:true, listingUrl:job.canonical_url, url:'https://example.invalid/apply'};
  assert.ok(context.routeContactActions(route, job, {source_application_url:route.url}));
  assert.equal(context.routeContactActions(route, job, {source_application_url:'https://example.invalid/new'}), null);
  assert.equal(context.routeContactActions({...route,listingUrl:'https://example.invalid/old'}, job, {source_application_url:route.url}), null);
  assert.equal(context.routeContactActions(route, job, {}), null);

  current = false;
  await button.handler();
  assert.equal(opened.length, 1);
  assert.equal(check.current, false);
  assert.match(notices[0], /saved listing changed/);
  await box.children[2].children[2].handler();
  assert.equal(opened.length, 1);
  assert.equal(requests.length, 2);

  const response = {
    status:'complete', checked_url:job.canonical_url, result:'review',
    current:true, listing_identity:identity, listing_revision:check.revision,
    contacts:Array.from({length:16}, (_,i) => ({address:`${i}@example.invalid`})),
  };
  assert.equal(context.applicationCheckState(response).contacts.length, 16);
  assert.throws(() => context.applicationCheckState({...response,listing_revision:null}), /incomplete/);
  console.log('Route contact UI checks passed.');
}

run().catch(error => { console.error(error); process.exitCode = 1; });
