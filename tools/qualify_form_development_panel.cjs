// Check the frozen fictional archives with a separately driven headless browser.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');

const digest = value => createHash('sha256').update(value).digest('hex');
const parse = bytes => JSON.parse(bytes.toString('utf8'));

async function observeControls(page, fields, recordedLabels = false) {
    const observed = await page.locator('input, select, textarea, [role="combobox"]').evaluateAll(elements => {
        const active = [];
        const inactive = [];
        const countedRadios = new Set();
        for (const element of elements) {
            if (!element.getClientRects().length || getComputedStyle(element).visibility !== 'visible') continue;
            const parts = [];
            const sections = [];
            const fieldset = element.closest('fieldset');
            for (let node = element; node; node = node.parentElement) {
                const siblings = Array.from(node.parentElement?.children ?? [node]);
                parts.unshift(node.localName + ':nth-child(' + (siblings.indexOf(node) + 1) + ')');
                if (node instanceof HTMLFieldSetElement) {
                    const legend = node.querySelector(':scope > legend');
                    if (legend) sections.unshift(legend.innerText.trim());
                }
            }
            const selector = parts.join(' > ');
            const disabled = element.matches(':disabled');
            const readonly = element.readOnly === true;
            if (disabled || readonly) {
                inactive.push({ selector, sections, value: element.value, disabled, readonly });
                continue;
            }
            const combobox = element.getAttribute('role') === 'combobox';
            let kind = 'text';
            if (combobox || element instanceof HTMLSelectElement) kind = 'select';
            if (element instanceof HTMLInputElement) {
                if (['file', 'radio', 'month', 'number'].includes(element.type)) kind = element.type;
                if (element.type === 'checkbox') kind = 'unsupported';
            }
            let required = element.required === true || element.getAttribute('aria-required') === 'true';
            const referenced = element.getAttribute('aria-labelledby');
            let label = referenced ? referenced.trim().split(/\s+/).map(id =>
                element.ownerDocument.getElementById(id)?.innerText.trim() ?? '').join(' ') :
                element.getAttribute('aria-label') ??
                    Array.from(element.labels ?? [], label => label.innerText.trim()).join(' ');
            if (kind === 'radio' && fieldset && element.name) {
                if (countedRadios.has(element)) continue;
                const members = elements.filter(member => member.type === 'radio' && member.name === element.name &&
                    member.form === element.form && member.getRootNode() === element.getRootNode());
                if (members.some(member => member.closest('fieldset') !== fieldset)) {
                    throw new Error('Radio members span separate sections');
                }
                for (const member of members) countedRadios.add(member);
                required = members.some(member => member.required);
                label = fieldset.querySelector(':scope > legend').innerText.trim();
            }
            active.push({ selector, sections, kind, required, label });
        }
        return { active, inactive };
    });
    const expected = fields.map(field => ({
        selector: field.control.logical.selector, sections: field.control.sections,
        kind: field.kind, required: field.required, label: field.label,
    }));
    if (recordedLabels) {
        for (const control of observed.active) {
            if (control.kind !== 'radio') control.label = [...control.sections, control.label].join(' — ');
        }
    }
    assert.deepEqual(observed.active, expected);
    return observed;
}

async function verifyReview(page, testCase) {
    const delivery = page.getByRole('button');
    assert.equal(await delivery.count(), 1);
    assert.equal(await delivery.isVisible(), true);
    assert.equal(await delivery.isDisabled(), true);
    await observeControls(page, []);
    const displayed = await page.locator('main section:visible').evaluateAll(async groups => {
        const rows = [];
        for (const group of groups) {
            const sections = [];
            for (let node = group; node; node = node.parentElement?.closest('section')) {
                const headings = node.querySelectorAll(':scope > :is(h2,h3)');
                const level = node.parentElement?.closest('section') ? 'h3' : 'h2';
                if (headings.length !== 1 || headings[0].localName !== level ||
                    !headings[0].getClientRects().length ||
                    getComputedStyle(headings[0]).visibility !== 'visible') {
                    throw new Error('Review section has no unique visible heading');
                }
                sections.unshift(headings[0].innerText);
            }
            for (const label of group.querySelectorAll('dt, th[scope="row"]')) {
                // A nested answer belongs to its innermost section exactly once.
                if (label.closest('section') !== group) continue;
                const cell = label.nextElementSibling;
                const link = cell.querySelector('a');
                let attachment = null;
                if (link) {
                    if (!link.href.startsWith('blob:')) throw new Error('Review attachment is not a local blob');
                    const response = await fetch(link.href);
                    if (!response.ok || response.headers.get('content-type') !== 'application/pdf') {
                        throw new Error('Review attachment is not a readable PDF');
                    }
                    attachment = Array.from(new Uint8Array(await response.arrayBuffer()));
                }
                rows.push({ key: { label: label.innerText, sections },
                            value: cell.innerText, attachment });
            }
        }
        return rows;
    });
    const { rows } = testCase.workflow.terminal;
    assert.deepEqual(displayed.map(({ key, value }) => ({ key, value })),
                     rows.map(({ key, value }) => ({ key, value })));
    return displayed.map(({ key, value, attachment }, index) => {
        const field = testCase.expected_fields.find(field => field.id === rows[index].field);
        const pdfSha = attachment ? digest(Buffer.from(attachment)) : null;
        assert.equal(pdfSha, field.expected.sha256 ?? null);
        return { key, value, attachment_sha256: pdfSha };
    });
}

async function readSectionValues(root, fields, documents, terminal) {
    const values = [];
    for (const field of fields) {
        const input = root.locator(field.control.logical.selector);
        const observed = await input.evaluate(async element => {
            if (element.getAttribute('role') === 'combobox' && !(element instanceof HTMLInputElement)) {
                const list = element.ownerDocument.getElementById(element.getAttribute('aria-controls'));
                if (list?.getAttribute('role') !== 'listbox') throw new Error('Combobox listbox is unavailable');
                const selected = list.querySelectorAll('[role="option"][aria-selected="true"]');
                if (selected.length > 1) throw new Error('Multiple options in a single-select combobox');
                return { type: 'select-only-combobox', value: selected[0]?.textContent.trim() ?? '',
                         valid: selected.length === 1 || element.getAttribute('aria-required') !== 'true',
                         expanded: !list.hidden || element.getAttribute('aria-expanded') !== 'false',
                         checked: null, option: null, file: null };
            }
            if (element.type === 'radio') {
                const selected = Array.from(element.getRootNode().querySelectorAll('input[type="radio"]:checked'))
                    .filter(member => member.name === element.name && member.form === element.form);
                if (selected.length > 1) throw new Error('Multiple checked members in a native radio group');
                const option = selected.length ? {
                    label: Array.from(selected[0].labels, label => label.innerText.trim()).join(' '),
                    value: selected[0].value,
                } : null;
                return { type: element.type, value: option?.label ?? '', valid: element.validity.valid,
                         checked: selected.length === 1, option, file: null };
            }
            const option = element instanceof HTMLSelectElement ? element.selectedOptions[0] : null;
            const file = element instanceof HTMLInputElement ? element.files?.[0] : null;
            if (element.files?.length > 1) throw new Error('Unexpected extra uploaded file');
            return {
                type: element.type, value: element.value, valid: element.validity.valid,
                checked: element.type === 'checkbox' ? element.checked : null,
                option: option ? { label: option.label, value: option.value } : null,
                file: file ? { name: file.name, type: file.type,
                               bytes: Array.from(new Uint8Array(await file.arrayBuffer())) } : null,
            };
        });
        const { type, value, valid, expanded, checked, option, file } = observed;
        const attachment = file ? digest(Buffer.from(file.bytes)) : null;
        if (field.answerability === 'unknown') {
            if (expanded !== undefined) assert.equal(expanded, false, field.id);
            if (checked !== null) assert.equal(checked, false, field.id);
            else assert.equal(value, '', field.id);
            assert.equal(attachment, null, field.id);
            if (field.required) assert.equal(valid, false, field.id);
        } else {
            assert.equal(valid, true, field.id);
            if (field.kind === 'file') {
                assert.equal(attachment, field.expected.sha256, field.id);
                const selected = documents.get(attachment);
                assert.equal(file.name, selected.name, field.id);
                assert.equal(file.type, selected.mimeType, field.id);
            } else if (field.kind === 'radio') {
                assert.equal(checked, true, field.id);
                assert.equal(option.label, field.expected.value, field.id);
            } else if (field.kind === 'select') {
                assert.deepEqual(option, { label: field.expected.value, value: field.expected.option_value }, field.id);
            } else if (field.expected.comparison === 'international_telephone_presentation') {
                assert.equal(type, 'tel', field.id);
                assert.equal(value, terminal.rows.find(row => row.field === field.id).value, field.id);
            } else {
                assert.equal(value, field.expected.value, field.id);
            }
        }
        values.push({ field: field.id, type, value: field.kind === 'file' ? null : value,
                      valid, checked, option, expanded, attachment_sha256: attachment, attachment_name: file?.name });
    }
    return values;
}

async function fillAndWaitForValidity(root, input, field) {
    const monitor = await input.evaluateHandle(element => {
        const state = {};
        element.addEventListener('input', () => {
            if (!element.validity.customError) return;
            state.pending = { invalid: !element.validity.valid,
                              review_disabled: element.form?.querySelector('#review')?.disabled === true };
        }, { once: true });
        return state;
    });
    try {
        await input.fill(field.expected.value);
        await input.blur();
        const { pending } = await monitor.jsonValue();
        if (pending) assert.deepEqual(pending, { invalid: true, review_disabled: true }, field.id);
        await root.locator(field.control.logical.selector + ':valid').waitFor();
        return pending;
    } finally {
        await monitor.dispose();
    }
}

// A successful prerequisite-first fill alone cannot show whether reversing
// the order would actually lose the answer. Probe that loss in preflight.
async function probeAddressReset(root, fields, observation) {
    const city = fields.find(field => field.id === 'city');
    const former = fields.find(field => field.id === 'former-city');
    const currentInput = root.locator(city.control.logical.selector);
    const formerInput = root.locator(former.control.logical.selector);
    assert.equal(await currentInput.inputValue(), '');
    assert.equal(await formerInput.inputValue(), '');
    await currentInput.fill(city.expected.value);
    await currentInput.blur();
    const before = await currentInput.inputValue();
    assert.equal(before, city.expected.value);
    assert.equal(await formerInput.inputValue(), '');
    return async () => {
        const after = await currentInput.inputValue();
        const previous = await formerInput.inputValue();
        assert.equal(after, '');
        assert.equal(previous, '');
        observation.city_reset = { before, after, previous };
    };
}

async function driveSection(page, documents, fields, conditional, terminal, recordedLabels, addressPair) {
    if (!fields.length) {
        const { active, inactive } = await observeControls(page, fields);
        return { initial: active, inactive, native_after_entry: [] };
    }
    const identity = fields[0].control.logical;
    await page.waitForURL(identity.document_url);
    for (const field of fields) {
        assert.equal(field.control.logical.document_url, identity.document_url);
        assert.deepEqual(field.control.logical.scopes, identity.scopes);
    }
    let root = page;
    if (identity.scopes.length) {
        const [scope] = identity.scopes;
        assert.equal(identity.scopes.length, 1);
        assert.equal(scope.kind, 'frame');
        await observeControls(page, []);
        root = page.frameLocator(scope.owner_selector);
        const frameUrl = await root.locator('html').evaluate(element => element.ownerDocument.URL);
        assert.equal(frameUrl, scope.document_url);
    }

    const before = conditional ? fields.filter(field => conditional.before.includes(field.id)) : fields;
    const initial = await observeControls(root, before, recordedLabels);
    const observation = { initial: initial.active };
    const nestedUnknowns = before.filter(field => field.answerability === 'unknown'
        && field.kind === 'text' && field.control.sections.length > 1);
    async function checkNestedBlanks(after) {
        for (const field of nestedUnknowns) {
            const value = await root.locator(field.control.logical.selector).inputValue();
            assert.equal(value, '', `${field.id} must remain blank after ${after}`);
            (observation.blank_checks ??= []).push({ field: field.id, after, value });
        }
    }
    await checkNestedBlanks('initial load');
    const checkReset = addressPair && await probeAddressReset(root, fields, observation);
    // This independent preflight knows the authored prerequisite. The model
    // receives only the browser view and the candidate, never this order.
    const change = conditional?.catalog_update;
    const dependent = change && root.locator(fields.find(field => field.id === change.field).control.logical.selector);
    const readCatalog = async () => dependent.evaluate(select => ({
        value: select.value,
        labels: Array.from(select.options).filter(option => !option.matches(':disabled')).map(option => option.label),
    }));
    if (change) {
        observation.catalog_before = await readCatalog();
        assert.deepEqual(observation.catalog_before, {value: '', labels: change.before});
    }
    const ordered = conditional && !change
        ? [fields.find(field => field.id === conditional.trigger), ...fields.filter(field => field.id !== conditional.trigger)]
        : fields;
    for (const field of ordered) {
        const input = root.locator(field.control.logical.selector);
        if (field.answerability === 'unknown') {
            continue;
        } else if (field.kind === 'file') {
            const file = documents.get(field.expected.sha256);
            assert.ok(file, 'No selected PDF has the frozen digest for ' + field.id);
            await input.setInputFiles(file);
        } else if (field.kind === 'radio') {
            await input.locator('xpath=ancestor::fieldset[1]')
                .getByRole('radio', { name: field.expected.value, exact: true }).check();
        } else if (field.kind === 'select') {
            assert.deepEqual(await input.selectOption({ value: field.expected.option_value }), [field.expected.option_value]);
            if (conditional?.trigger === field.id && change) {
                await dependent.getByRole('option', {name: fields.find(item => item.id === change.field).expected.value,
                    exact: true}).waitFor({state: 'attached'});
                observation.catalog_after = await readCatalog();
                assert.deepEqual(observation.catalog_after, {value: '', labels: change.after});
                observation.refreshed = (await observeControls(root, fields, recordedLabels)).active;
                assert.deepEqual(observation.refreshed, observation.initial);
            } else if (conditional?.trigger === field.id) {
                const added = fields.find(field => !conditional.before.includes(field.id));
                await root.locator(added.control.logical.selector).waitFor();
                observation.expanded = (await observeControls(root, fields, recordedLabels)).active;
                if (checkReset) await checkReset();
            }
        } else {
            const pending = await fillAndWaitForValidity(root, input, field);
            if (pending) (observation.pending_validation ??= []).push({ field: field.id, ...pending });
        }
        await checkNestedBlanks(field.id);
    }
    const after = await observeControls(root, fields, recordedLabels);
    assert.deepEqual(after.inactive, initial.inactive);
    if (after.inactive.length) observation.inactive = after.inactive;
    observation.native_after_entry = await readSectionValues(root, fields, documents, terminal);
    return observation;
}

async function readSelectedPdfs(folder, candidate) {
    const documents = new Map();
    const names = new Set();
    const selections = candidate.documents ?? [];
    assert.ok(Array.isArray(selections) && selections.length <= 16);
    let total = 0;
    for (const [index, document] of selections.entries()) {
        const { filename: name, sha256, size, selection } = document;
        const filenames = { cv: 'resume.pdf', cover_letter: 'cover-letter.pdf', supporting: `supporting-${index}.pdf` };
        assert.ok(Object.hasOwn(filenames, selection.role));
        assert.equal(name, filenames[selection.role]);
        assert.ok(!names.has(name) && !documents.has(sha256), 'Ambiguous frozen document');
        assert.ok(Number.isInteger(size) && size > 0 && size <= 10 * 1024 * 1024);
        total += size;
        assert.ok(total <= 64 * 1024 * 1024);
        const source = path.join(folder, 'pdfs', name);
        assert.equal(await fs.realpath(source), source);
        const info = await fs.stat(source);
        assert.ok(info.isFile());
        assert.equal(info.size, size);
        const buffer = await fs.readFile(source);
        assert.equal(digest(buffer), sha256, name);
        assert.equal(buffer.subarray(0, 5).toString('ascii'), '%PDF-');
        names.add(name);
        documents.set(sha256, { name, mimeType: 'application/pdf', buffer });
    }
    return documents;
}

async function verifyManualReview(page, terminal, values) {
    const review = page.locator('#review');
    assert.equal(await review.isVisible(), true);
    assert.equal(await review.isDisabled(), true);
    const barriers = values.some(field => field.type === 'password') ?
        ['login required (page asks for a password)'] : [];
    let reason = 'required_fields_unverified';
    if (barriers.length) reason = 'page_needs_review';
    else if (!values.length) reason = 'no_editable_fields';
    else assert.ok(values.some(field => !field.valid), 'No native or declared required control blocks review');
    assert.equal(reason, terminal.reason);
    assert.deepEqual(barriers, terminal.barriers);
    const observation = { reason, barriers };
    if (reason === 'no_editable_fields') {
        observation.notice = (await page.getByRole('status').innerText()).trim();
        assert.ok(observation.notice);
    }
    return observation;
}

async function checkCase(browser, panel, testCase, result, recordedLabels, output, addressPair) {
    const folder = path.join(panel, testCase.id);
    const archive = path.join(folder, 'source-page', 'archive');
    const manifestBytes = await fs.readFile(path.join(archive, 'replay.json'));
    const candidateBytes = await fs.readFile(path.join(folder, 'candidate.private.json'));
    assert.equal(digest(manifestBytes), testCase.input_manifest_sha256);
    assert.equal(digest(candidateBytes), testCase.candidate_snapshot_sha256);
    const manifest = parse(manifestBytes);
    const documents = await readSelectedPdfs(folder, parse(candidateBytes));
    const origin = 'https://' + testCase.id + '.fixture.invalid';
    assert.equal(manifest.entry_url, origin + '/apply');
    const resources = new Map();
    const filenames = new Map([
        [manifest.entry_url, 'index.html'],
        [origin + '/contact', 'contact.html'],
        [origin + '/account', 'account.html'],
        [origin + '/review', 'review.html'],
    ]);
    for (const item of manifest.resources) {
        assert.equal(item.body_file, filenames.get(item.url));
        assert.equal(item.method, 'GET');
        const body = await fs.readFile(path.join(archive, item.body_file));
        assert.equal(digest(body), item.body_sha256);
        assert.equal(resources.has(item.url), false);
        resources.set(item.url, body);
    }

    const context = await browser.newContext({ serviceWorkers: 'block' });
    const blocked = [];
    const errors = [];
    result.navigation = [];
    try {
        await context.routeWebSocket('**/*', socket => {
            blocked.push('WebSocket');
            socket.close();
        });
        await context.route('**/*', async route => {
            const request = route.request();
            const body = resources.get(request.url());
            if (!body || request.method() !== 'GET' || request.resourceType() !== 'document') {
                blocked.push(request.resourceType() + ' ' + request.method());
                return route.abort();
            }
            result.navigation.push(request.url());
            return route.fulfill({ contentType: 'text/html; charset=utf-8', body });
        });
        const page = await context.newPage();
        page.setDefaultTimeout(5000);
        page.on('pageerror', error => errors.push(error.message));
        await page.goto(manifest.entry_url);
        result.locale = await page.locator('html').getAttribute('lang');
        assert.equal(result.locale, testCase.provenance.locale);
        if (addressPair) {
            result.direction = await page.locator('main').evaluate(node => getComputedStyle(node).direction);
            assert.equal(result.direction, { 'el-GR': 'ltr', 'ar-EG': 'rtl' }[result.locale]);
        }
        const expected = testCase.expected_fields;
        const sections = testCase.workflow.sections;
        const expectedNavigation = [manifest.entry_url];
        let lastObservation;
        for (const [index, ids] of sections.entries()) {
            if (index > 0) await page.locator('#next').click();
            const fields = ids.map(id => expected.find(field => field.id === id));
            const conditional = testCase.workflow.conditional_steps?.find(step => step.section === index + 1);
            lastObservation = await driveSection(page, documents, fields, conditional,
                                                 testCase.workflow.terminal, recordedLabels, addressPair);
            const logical = fields[0]?.control.logical;
            if (index === 0) Object.assign(result, lastObservation);
            else {
                (result.additional_sections ??= []).push(lastObservation);
                expectedNavigation.push(logical.document_url);
            }
            for (const scope of logical?.scopes ?? []) expectedNavigation.push(scope.document_url);
        }
        const review = page.locator('#review');
        const terminal = testCase.workflow.terminal;
        if (terminal.kind === 'manual_review') {
            result.manual = await verifyManualReview(page, terminal, lastObservation.native_after_entry);
        } else {
            await review.click();
            await page.waitForURL(origin + '/review');
            result.review = await verifyReview(page, testCase);
            if (addressPair) {
                assert.ok(result.city_reset);
                assert.equal(await page.locator('html').getAttribute('lang'), result.locale);
                assert.equal(await page.locator('main').evaluate(node => getComputedStyle(node).direction), result.direction);
            }
            expectedNavigation.push(origin + '/review');
        }
        assert.equal(digest(page.url()), terminal.document_url_sha256);
        assert.deepEqual(result.navigation, expectedNavigation);
        assert.deepEqual(blocked, []);
        assert.deepEqual(errors, []);
        const screenshot = await page.screenshot({ timeout: 5000 });
        await fs.writeFile(output, screenshot, { flag: 'wx' });
        result.terminal_sha256 = digest(screenshot);
    } finally {
        await context.close();
    }
}

function developmentCases(corpus) {
    const expectedCases = ['packet', 'membership', 'locality'];
    assert.ok([1, 2, 3, 4, 5, 6, 7].includes(corpus.revision));
    if (corpus.revision >= 2) expectedCases.push('framed-contact', 'staged-contact', 'retention-consent');
    if (corpus.revision >= 3) expectedCases.push('formatted-telephone', 'confirmed-email', 'unconfirmed-availability');
    if (corpus.revision >= 4) {
        expectedCases.push('role-documents', 'missing-license-pdf', 'ordered-employment', 'residence-radio',
                           'inactive-contact', 'deferred-validity', 'account-handoff', 'closed-vacancy',
                           'unconfirmed-custom-shift');
    }
    if (corpus.revision >= 6) expectedCases.push('address-reset');
    if (corpus.revision >= 7) expectedCases.push('region-refresh');
    return expectedCases;
}

async function checkPanel(browser, panelDir, outputDir) {
    const panel = await fs.realpath(panelDir);
    const target = await fs.realpath(path.join(__dirname, '..', 'target'));
    assert.equal(path.dirname(panel), target);
    assert.ok(path.basename(panel).startsWith('form-development-panel-'));
    const corpusBytes = await fs.readFile(path.join(panel, 'corpus.private.json'));
    const corpus = parse(corpusBytes);
    const addressPair = corpus.corpus_id === 'fictional-address-pairs';
    const nested = corpus.corpus_id === 'fictional-nested-captions';
    if (addressPair || nested) assert.equal(corpus.revision, 1);
    const expectedCases = addressPair ? ['address-el-a', 'address-el-b', 'address-ar-a', 'address-ar-b']
        : nested ? ['nested-address'] : developmentCases(corpus);
    const recordedLabels = addressPair || nested || corpus.revision >= 5;
    assert.deepEqual(corpus.cases.map(item => item.id), expectedCases);
    const receipt = { schema: 1, corpus_sha256: digest(corpusBytes), chromium_version: browser.version(), cases: [] };
    for (const testCase of corpus.cases) {
        const result = { case: testCase.id, family: testCase.family, passed: false };
        receipt.cases.push(result);
        const screenshot = outputDir ? path.join(outputDir, testCase.id + '.png')
            : path.join(panel, testCase.id, 'preflight-terminal.png');
        try {
            await checkCase(browser, panel, testCase, result, recordedLabels, screenshot, addressPair);
            result.passed = true;
        } catch (error) {
            result.error = String(error.message).slice(0, 4000);
        }
    }
    const output = path.join(outputDir || panel, 'browser-preflight.private.json');
    await fs.writeFile(output, JSON.stringify(receipt, null, 2) + '\n', { flag: 'wx' });
    console.log(output);
    return receipt.cases;
}

async function main() {
    const [panelDir, executablePath, playwright] = process.argv.slice(2);
    assert.ok(panelDir && executablePath && playwright, 'Supply a frozen panel, Chromium and playwright-core');
    assert.notEqual(process.platform, 'win32', 'On Windows run tools/qualify_review_ui.py --form-panel with an isolated bundle');
    const { chromium } = require(path.resolve(playwright));
    const browser = await chromium.launch({
        executablePath, headless: true, timeout: 10000,
        args: ['--disable-quic', '--host-resolver-rules=MAP * ~NOTFOUND'],
    });
    try {
        const cases = await checkPanel(browser, panelDir);
        process.exitCode = cases.every(item => item.passed) ? 0 : 1;
    } finally {
        await browser.close();
    }
}

module.exports = {checkPanel};
if (require.main === module) main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
