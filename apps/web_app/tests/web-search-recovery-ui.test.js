const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let webSearchFollowing=');
const end = source.indexOf('\nlet webBatchRunning', start);
const retryStart = source.indexOf('function appendSearchTaskRetry(');
const retryEnd = source.indexOf('\n/**', retryStart);
assert.ok(start >= 0 && end > start, 'single web-search controller must exist');
assert.ok(retryStart >= 0 && retryEnd > retryStart, 'shared task retry control must exist');

async function fixture({saved, pending, statuses}) {
    const calls = [];
    const rows = [];
    const storage = new Map(saved ? [['waypoint-web-search', saved]] : []);
    const button = {disabled: false, focus() { this.focused = true; }};
    const form = {
        elements: {provider: {value: 'https://example.invalid/'}, query: {value: 'Fictional engineer'}},
        querySelector() { return button; },
        addEventListener(_type, listener) { this.submit = listener; },
    };
    const panel = {
        replaceChildren(...children) { rows.splice(0, rows.length, ...children); },
        append(...children) { rows.push(...children); },
    };
    const notices = [];
    vm.runInNewContext(source.slice(retryStart, retryEnd) + '\n' + source.slice(start, end), {
        webSearchFollowing: false,
        document: {querySelector(selector) {
            if (selector === '#web-search') return form;
            if (selector === '#web-search button[type=submit]') return button;
            if (selector === '#web-search-results') return panel;
            throw Error(selector);
        }},
        sessionStorage: {
            getItem: key => storage.get(key) || null,
            setItem: (key, value) => storage.set(key, value),
            removeItem: key => storage.delete(key),
        },
        element: (_tag, text) => ({text, addEventListener(_type, listener) { this.click = listener; }, focus() { this.focused = true; }}),
        notify: message => notices.push(message),
        searchPlanBinding: () => null,
        searchCoverage: () => 'fixture coverage',
        webCandidate: candidate => ({text: candidate.title}),
        URL,performance:{now:()=>0},newDraftRequestId:()=> 'b-'+'a'.repeat(32),setTimeout: resolve => resolve(),
        async api(path, body) {
            calls.push([path, body.task_id]);
            let result;
            if (path === '/api/web-search/pending') result = pending;
            else if (path === '/api/web-search/start') result = {task_id:'web-search-'+body.request_id};
            else if (path === '/api/web-search/status') {result=statuses.shift();if(result&&!(result instanceof Error)&&body.provider)result={...result,...body};}
            else throw Error(path);
            if (result instanceof Error) throw result;
            return result;
        },
    });
    await new Promise(resolve => setImmediate(resolve));
    return {calls, rows, storage, button, form, notices};
}

const completed = {status: 'complete', data: {results: [{title: 'Exact fictional job'}]}};

(async () => {
    const restored = await fixture({saved: 'stored-search', pending: Error('Pending lookup interrupted'), statuses: [completed]});
    assert.deepEqual(restored.calls.map(([path, id]) => [path.split('/').at(-1), id]),
        [['status','stored-search']]);
    assert.ok(restored.rows.some(row => row.text === 'Exact fictional job'));

    const interrupted = await fixture({saved: 'stored-search', pending: {task_id: null}, statuses: [{status: 'incomplete'}, {status: 'complete', data: {}}, completed]});
    assert.equal(interrupted.storage.get('waypoint-web-search'), 'stored-search');
    const retry = interrupted.rows.find(row => row.text === 'Recover search results');
    assert.ok(retry);
    await retry.click();
    const nextRetry = interrupted.rows.find(row => row.text === 'Recover search results');
    assert.ok(nextRetry.focused);
    await nextRetry.click();
    assert.deepEqual(interrupted.calls.filter(([path]) => path.endsWith('/status')).map(([, id]) => id), ['stored-search', 'stored-search', 'stored-search']);
    assert.ok(interrupted.rows.some(row => row.text === 'Exact fictional job'));
    assert.ok(!interrupted.calls.some(([path]) => path.endsWith('/start')));
    assert.equal(interrupted.button.disabled, false);
    assert.equal(interrupted.button.focused, true);

    const started = await fixture({pending: {task_id: null}, statuses: [Error('Connection interrupted'), completed]});
    await started.form.submit({preventDefault() {}, currentTarget: started.form});
    await started.rows.find(row => row.text === 'Recover search results').click();
    assert.deepEqual(started.calls.filter(([path]) => path.endsWith('/status')).map(([, id]) => id), ['web-search-b-'+'a'.repeat(32),'web-search-b-'+'a'.repeat(32)]);
    assert.equal(started.calls.filter(([path]) => path.endsWith('/start')).length, 1);

    const missing = await fixture({saved: 'missing-search', pending: {task_id: null}, statuses: [Object.assign(Error('Web search not found'),{httpStatus:400})]});
    assert.equal(missing.storage.has('waypoint-web-search'), false);
    assert.ok(!missing.rows.some(row => row.text === 'Recover search results'));

    const failed = await fixture({saved: 'failed-search', pending: {task_id: null}, statuses: [{status: 'failed', error: 'Search stopped'}]});
    assert.equal(failed.storage.has('waypoint-web-search'), false);
    assert.deepEqual(failed.rows.map(row => row.text), ['Search stopped']);
    console.log('Single web-search recovery UI checks passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
