const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('const pendingSearchPhraseChoices');
const end = source.indexOf("\ndocument.querySelector('#jobicy-search')", start);
assert.ok(start >= 0 && end > start, 'search planning UI must exist');

async function fixture(saved, active, current = true, query = 'Fictional engineer', stopPlan = false, options = {}) {
    const storage = new Map(saved ? [['waypoint-search-plan', saved]] : []);
    const calls = [];
    const notices = [];
    const button = { disabled: false, addEventListener(_name, listener) { this.generate = listener; }, focus() { this.focused = true; } };
    const field = { value: '', dataset: {}, events: {}, closest() { return null; }, focus() {}, addEventListener(name, listener) { this.events[name] = listener; } };
    const panel = { rows: [], replaceChildren(...rows) { this.rows = rows; }, append(row) { this.rows.push(row); } };
    let finish;
    const stopped = new Promise(resolve => { finish = resolve; });
    const context = {
        document: { querySelector(selector) {
            if (selector === '#plan-search') return button;
            if (selector === '#search-phrases') return panel;
            if (selector === '#web-search input[name=query]') return field;
            if (selector === '#jobicy-search input[name=keyword]') return field;
            if (selector === '#web-search-batch textarea[name=queries]') return field;
            throw Error(`Unexpected selector ${selector}`);
        } },
        sessionStorage: { getItem: key => storage.get(key) || null, setItem: (key, value) => storage.set(key, value), removeItem: key => storage.delete(key) },
        element: (_tag, text) => ({ text, isConnected: true, children: [], events: {}, append(...children) { this.children.push(...children); }, addEventListener(name, handler) { this.events[name] = handler; }, remove() {}, focus() { this.focused = true; } }),
        notify: message => notices.push(message), setTimeout: callback => callback(),
        api: async (path, body) => {
            calls.push([path, body]);
            if (path === '/api/search-plan/pending') {
                if (options.pendingError) throw Error(options.pendingError);
                return { task_id: active };
            }
            if (path === '/api/search-plan/start' && options.startTask) return {task_id: options.startTask};
            if (path === '/api/search-plan/status') {
                if (options.statuses?.length) {
                    const status = options.statuses.shift();
                    if (status instanceof Error) throw status;
                    return status;
                }
                return stopPlan ? stopped : { status: 'complete', queries: Array.isArray(query) ? query : [query], input_digest: 'fixture-digest', omitted_private: 1, omitted_invalid: 2 };
            }
            if (path === '/api/search-plan/cancel' && stopPlan) {
                finish({status:'cancelled'});
                return {status:'stopping'};
            }
            if (path === '/api/search-plan/current') return typeof current === 'function' ? current() : { current };
            throw Error(`Unexpected request ${path}`);
        },
    };
    vm.runInNewContext(source.slice(start, end), context);
    await new Promise(resolve => setImmediate(resolve));
    if (stopPlan) {
        const stop = panel.rows.find(row => row.text === 'Stop');
        assert.ok(stop);
        await stop.events.click();
        assert.equal(stop.disabled, true);
        await new Promise(resolve => setImmediate(resolve));
    }
    return { storage, calls, button, panel, field, notices };
}

(async () => {
    const newer = await fixture('old-plan', 'new-plan');
    assert.equal(newer.storage.get('waypoint-search-plan'), 'new-plan');
    assert.equal(newer.calls[1][1].task_id, 'new-plan');
    assert.equal(newer.button.disabled, false);
    assert.ok(newer.panel.rows.some(row => row.children?.some(child => child.text === 'Fictional engineer')));
    assert.ok(newer.panel.rows.some(row => row.text.includes('1 suggested phrase was omitted')));
    assert.ok(newer.panel.rows.some(row => row.text.includes('2 unusable model suggestions were omitted')));
    const currentPhrase = newer.panel.rows.find(row => row.children?.some(child => child.text === 'Fictional engineer'));
    await currentPhrase.children.find(child => child.text === 'Use on web').events.click();
    assert.equal(newer.field.value, 'Fictional engineer');
    assert.equal(newer.field.dataset.planDigest, 'fixture-digest');
    const bindingStart = source.indexOf('function searchPlanBinding(');
    const bindingEnd = source.indexOf('\nfor (const selector', bindingStart);
    assert.ok(bindingStart >= 0 && bindingEnd > bindingStart);
    const binding = vm.runInNewContext(`(${source.slice(bindingStart, bindingEnd)})`);
    assert.equal(binding(newer.field), 'fixture-digest');
    newer.field.value = 'Manually revised search';
    assert.equal(binding(newer.field), null);
    assert.equal(newer.field.dataset.planDigest, undefined);
    const replay = await fixture('new-plan', null);
    assert.equal(replay.calls[1][1].task_id, 'new-plan');
    assert.ok(!replay.calls.some(([path]) => path === '/api/search-plan/start'));
    const stopped = await fixture(null, 'active-plan', true, 'Fictional engineer', true);
    assert.equal(stopped.calls.find(([path]) => path === '/api/search-plan/cancel')[1].task_id, 'active-plan');
    assert.equal(stopped.storage.has('waypoint-search-plan'), false);
    assert.equal(stopped.button.disabled, false);
    assert.equal(stopped.panel.rows[0].text, 'Search planning stopped.');
    const stale = await fixture('new-plan', null, false);
    const phrase = stale.panel.rows.find(row => row.children?.some(child => child.text === 'Fictional engineer'));
    await phrase.children.find(child => child.text === 'Use on web').events.click();
    assert.equal(stale.field.value, '');
    assert.ok(stale.panel.rows.some(row => row.text.includes('changed')));
    assert.equal(stale.storage.get('waypoint-search-plan'), undefined);
    const longQuery='international materials research engineer semiconductor manufacturing Berlin';
    const longPlan=await fixture('new-plan',null,true,longQuery);
    const longRow=longPlan.panel.rows.find(row=>row.children?.some(child=>child.text===longQuery));
    assert.equal(longRow.children.find(child=>child.text==='Use on Jobicy').disabled,true);
    assert.ok(longRow.children.some(child=>child.text?.includes('Jobicy accepts up to 50 characters')));
    await longRow.children.find(child=>child.text==='Use on web').events.click();
    assert.equal(longPlan.field.value,longQuery);

    const checks = [];
    const delayed = await fixture('plan-with-two-phrases', null,
        () => new Promise(resolve => checks.push(resolve)), ['First fixture', 'Second fixture']);
    const choice = (phrase, label) => delayed.panel.rows.find(row => row.children?.some(child => child.text === phrase))
        .children.find(child => child.text === label);
    const first = choice('First fixture', 'Use on web');
    const second = choice('Second fixture', 'Use on web');
    const interrupted = first.events.click();
    delayed.field.value = 'My manually edited search';
    delayed.field.events.input();
    checks.shift()({current: true});
    await interrupted;
    assert.equal(delayed.field.value, 'My manually edited search');
    assert.equal(delayed.field.dataset.planDigest, undefined);

    const earlierChoice = first.events.click();
    const laterChoice = second.events.click();
    checks.shift()({current: true});
    await earlierChoice;
    assert.equal(delayed.field.value, 'My manually edited search');
    checks.shift()({current: true});
    await laterChoice;
    assert.equal(delayed.field.value, 'Second fixture');

    const batchChoice = choice('First fixture', 'Add to search list');
    const retiredChoice = batchChoice.events.click();
    batchChoice.isConnected = false;
    checks.shift()({current: false});
    await retiredChoice;
    assert.equal(delayed.storage.get('waypoint-search-plan'), 'plan-with-two-phrases');
    assert.ok(delayed.panel.rows.some(row => row.children?.some(child => child.text === 'Second fixture')));

    const recovered = await fixture('saved-plan', null, true, 'Recovered phrase', false,
        {pendingError: 'Pending plan lookup interrupted'});
    assert.deepEqual(recovered.calls.map(([path]) => path.split('/').at(-1)), ['pending', 'status']);
    assert.equal(recovered.calls[1][1].task_id, 'saved-plan');
    assert.ok(recovered.panel.rows.some(row => row.children?.some(child => child.text === 'Recovered phrase')));

    const generated = await fixture(null, null, true, 'Original suggestion', false,
        {startTask: 'generated-plan', statuses: [{status: 'pending_receipt'}, {status: 'complete'}]});
    await generated.button.generate({currentTarget: generated.button});
    assert.equal(generated.storage.get('waypoint-search-plan'), 'generated-plan');
    await generated.panel.rows.find(row => row.text === 'Recover search phrases').events.click();
    const retry = generated.panel.rows.find(row => row.text === 'Recover search phrases');
    assert.ok(retry.focused);
    await retry.events.click();
    assert.equal(generated.calls.filter(([path]) => path.endsWith('/start')).length, 1);
    assert.deepEqual(generated.calls.filter(([path]) => path.endsWith('/status')).map(([, body]) => body.task_id),
        ['generated-plan', 'generated-plan', 'generated-plan']);
    assert.ok(generated.panel.rows.some(row => row.children?.some(child => child.text === 'Original suggestion')));
    assert.ok(generated.button.focused);

    const changed = await fixture('superseded-plan', null, true, 'An earlier phrase', false,
        {statuses: [{status: 'stale', error: 'Search instructions changed; generate new phrases.'}]});
    assert.equal(changed.storage.has('waypoint-search-plan'), false);
    assert.deepEqual(changed.panel.rows.map(row => row.text), ['Search instructions changed; generate new phrases.']);
    assert.ok(!changed.calls.some(([path]) => path.endsWith('/start')));
    console.log('Search-plan recovery UI checks passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
