const {createHash, webcrypto} = require('node:crypto');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf(' const radioButton=');
const end = source.indexOf('\n for(const target of (result.links', start);
const reviewStart = source.indexOf('const selectedChoiceReviewKey =');
const reviewEnd = source.indexOf('const focusedControlReviewKey =', reviewStart);
assert.ok(start >= 0 && end > start && reviewStart >= 0 && reviewEnd > reviewStart);

class Node {
  constructor(tag, text = '') {
    this.tag = tag;
    this.text = text;
    this.children = [];
    this.listeners = {};
    this.textContent = '';
    this.isConnected = true;
  }

  setAttribute() {}
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  addEventListener(name, listener) { this.listeners[name] = listener; }
  click() { return this.listeners.click(); }
}

const element = (tag, text) => new Node(tag, text);
let requestId='',requestSequence=0;
const newRequestId=()=>requestId='b-'+(++requestSequence).toString(16).padStart(32,'0');
const visualIds=new Map();
function visualStart(name,body){assert.equal(body.request_id,requestId);const task=`form-control-vision-${body.request_id}`;visualIds.set(name,task);return {task_id:task};}
const stored = new Map();
const sessionStorage = {
  getItem: key => stored.get(key),
  setItem: (key, value) => stored.set(key, value),
  removeItem: key => stored.delete(key)
};
const run = vm.runInNewContext(
  `(function(panel, result, element, api) {
    const activeReviewSession = result.session_id;
    ${source.slice(reviewStart, reviewEnd)}
    ${source.slice(start, end)}
    return {radioButton, radioPanel};
  })`,
  {sessionStorage, setTimeout: callback => callback(), crypto: webcrypto, TextEncoder, newDraftRequestId:newRequestId}
);

(async () => {
  const calls = [];
  const answerText = 'I prefer Remote';
  const snapshot = 'a'.repeat(64);
  const group = {
    selector: '#group',
    label: 'Work arrangement',
    options: [
      {label: 'Remote', checked: false, disabled: false},
      {label: 'On site', checked: false, disabled: true}
    ],
    incomplete: false
  };

  const api = async (path, body) => {
    calls.push(path);
    switch (path) {
      case '/api/form/custom-radio-groups':
        return {groups: [group], incomplete: false, snapshot_digest: snapshot};
      case '/api/form/control-vision-pending':
      case '/api/form/custom-choice-advice-pending':
        return {active: false};
      case '/api/form/custom-radio-advice-start':
        assert.equal(body.answer, answerText);
        assert.equal(body.request_id,requestId);
        return {task_id: `form-choice-advice-${requestId}`};
      case '/api/form/custom-choice-advice-status':
        assert.equal(body.task_id,`form-choice-advice-${requestId}`);
        assert.equal(body.selector, group.selector);
        assert.equal(body.radio, true);
        assert.equal(body.answer_sha256, createHash('sha256').update(answerText).digest('hex'));
        return {status: 'complete', session_id: 'test', radio: true, advice: {option: 'Remote', evidence: 'Remote'}};
      case '/api/form/custom-radio-group-vision-start':
        assert.equal(body.selector, group.selector);
        assert.equal(body.option, undefined);
        return visualStart('group-task',body);
      case '/api/form/custom-radio-option-vision-start':
        assert.equal(body.session_id, 'test');
        assert.equal(body.selector, group.selector);
        assert.equal(body.option, 'Remote');
        assert.equal(body.snapshot_digest, snapshot);
        return visualStart('option-task',body);
      case '/api/form/control-vision-status': {
        const question = body.task_id === visualIds.get('group-task');
        assert.equal(body.session_id, 'test');
        assert.equal(body.radio_selector, group.selector);
        assert.equal(body.radio_option, question ? undefined : 'Remote');
        return {
          status: 'complete',
          rank_task_id: question ? 'custom-radio-group' : 'custom-radio-option',
          session_id: 'test',
          label: question ? group.label : 'Remote',
          comparison: 'label_observed',
          capture_saved: true,
          result_saved: true
        };
      }
      default:
        throw Error(path);
    }
  };
  const {radioButton, radioPanel} = run(new Node('panel'), {session_id: 'test'}, element, api);
  await radioButton.click();
  const [heading, question, options, answerLabel, suggest, advice] = radioPanel.children[0].children;
  assert.equal(heading.text, group.label);
  await question.children[0].click();
  assert.match(question.children[1].textContent, /observed this question/);
  const [enabled, disabled] = options.children;
  assert.equal(enabled.text, 'Remote — reported not selected');
  assert.equal(disabled.children[0].disabled, true);
  await enabled.children[0].click();
  assert.match(enabled.children[1].textContent, /Local vision observed/);

  assert.match(answerLabel.text, /fact or preference, not instructions/);
  answerLabel.children[0].value = answerText;
  await suggest.click();
  assert.match(advice.children[0].text, /Suggested option: Remote/);
  assert.match(advice.children[2].text, /does not verify your answer/);
  assert.equal(stored.size, 0);
  assert.deepEqual(calls, [
    '/api/form/custom-radio-groups',
    '/api/form/control-vision-pending',
    '/api/form/custom-radio-group-vision-start',
    '/api/form/control-vision-status',
    '/api/form/control-vision-pending',
    '/api/form/custom-radio-option-vision-start',
    '/api/form/control-vision-status',
    '/api/form/custom-choice-advice-pending',
    '/api/form/custom-radio-advice-start',
    '/api/form/custom-choice-advice-status'
  ]);

  const incomplete = run(new Node('panel'), {session_id: 'test'}, element, async () => ({
    groups: [{
      selector: '#unknown',
      label: 'Unknown',
      options: [{label: 'A', checked: null, disabled: false}],
      incomplete: true
    }],
    incomplete: true,
    snapshot_digest: 'b'.repeat(64)
  }));
  await incomplete.radioButton.click();
  const incompleteOption = incomplete.radioPanel.children[0].children[2].children[0];
  assert.equal(incompleteOption.children[0].disabled, true);
  assert.match(incomplete.radioPanel.children[1].text, /could not be inspected/);

  const exactApi = async path => {
    switch (path) {
      case '/api/form/custom-radio-groups':
        return {
          groups: [{...group, options: [{label: 'Yes', checked: false, disabled: false}]}],
          incomplete: false,
          snapshot_digest: 'c'.repeat(64)
        };
      case '/api/form/custom-choice-advice-pending':
        return {active: false};
      case '/api/form/custom-radio-advice-start':
        return {status: 'complete', session_id: 'test', radio: true, method: 'exact', advice: {option: 'Yes', evidence: 'Yes'}};
      default:
        throw Error(path);
    }
  };
  const exact = run(new Node('panel'), {session_id: 'test'}, element, exactApi);
  await exact.radioButton.click();
  const [, , , exactLabel, exactSuggest, exactAdvice] = exact.radioPanel.children[0].children;
  exactLabel.children[0].value = 'Yes';
  await exactSuggest.click();
  assert.match(exactAdvice.children[0].text, /Suggested option: Yes/);

  let starts = 0;
  let keepRunning = false;
  const statusReads = [];
  const recovered = run(new Node('panel'), {session_id: 'test'}, element, async (path, body) => {
    if (path === '/api/form/custom-radio-option-vision-start') {
      starts += 1;
      return visualStart(starts === 1 ? 'interrupted-option' : 'running-option',body);
    }
    if (path === '/api/form/control-vision-status') {
      statusReads.push(body.task_id);
      if (statusReads.length === 1) return {};
      if (keepRunning) return {status: 'running', session_id: 'test'};
    }
    return api(path, body);
  });
  await recovered.radioButton.click();
  const optionRow = recovered.radioPanel.children[0].children[2].children[0];
  const [retry, feedback] = optionRow.children;
  await retry.click();
  assert.match(feedback.textContent, /status reply was incomplete/);
  const receipt = JSON.parse(stored.get('waypoint-radio-option-vision'));
  assert.equal(receipt.task, visualIds.get('interrupted-option'));
  await retry.click();
  assert.match(feedback.textContent, /Local vision observed/);
  assert.equal(starts, 1);
  assert.deepEqual(statusReads, [visualIds.get('interrupted-option'), visualIds.get('interrupted-option')]);
  assert.equal(stored.size, 0);

  keepRunning = true;
  await retry.click();
  assert.match(feedback.textContent, /still running.*Retry/);
  assert.equal(retry.disabled, false);
  assert.deepEqual(statusReads.slice(2), Array(126).fill(visualIds.get('running-option')));
  assert.equal(JSON.parse(stored.get('waypoint-radio-option-vision')).task, visualIds.get('running-option'));
  keepRunning = false;
  await retry.click();
  assert.match(feedback.textContent, /Local vision observed/);
  assert.equal(statusReads.at(-1), visualIds.get('running-option'));
  assert.equal(starts, 2);
  assert.equal(stored.size, 0);

  console.log('Custom radio review UI checks passed.');
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
