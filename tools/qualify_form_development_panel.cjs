// Check the frozen fictional archives with a separately driven headless browser.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');

const digest = value => createHash('sha256').update(value).digest('hex');
const parse = bytes => JSON.parse(bytes.toString('utf8'));

async function observeControls(page, fields) {
    const observed = await page.locator('input, select, textarea').evaluateAll(elements =>
        elements.filter(element => element.getClientRects().length).map(element => {
            const parts = [];
            const sections = [];
            for (let node = element; node; node = node.parentElement) {
                const siblings = Array.from(node.parentElement?.children ?? [node]);
                parts.unshift(node.localName + ':nth-child(' + (siblings.indexOf(node) + 1) + ')');
                if (node instanceof HTMLFieldSetElement) {
                    sections.unshift(node.querySelector(':scope > legend').innerText.trim());
                }
            }
            let kind = 'text';
            if (element instanceof HTMLSelectElement) kind = 'select';
            if (element instanceof HTMLInputElement) {
                if (['file', 'radio', 'month', 'number'].includes(element.type)) kind = element.type;
                if (element.type === 'checkbox') kind = 'unsupported';
            }
            return {
                selector: parts.join(' > '), sections, kind, required: element.required,
                label: Array.from(element.labels).map(label => label.innerText.trim()).join(' '),
            };
        })
    );
    const expected = fields.map(field => ({
        selector: field.control.logical.selector, sections: field.control.sections,
        kind: field.kind, required: field.required, label: field.label,
    }));
    assert.deepEqual(observed, expected);
    return observed;
}

async function verifyReview(page, testCase) {
    assert.equal(await page.locator('#delivery').isDisabled(), true);
    await observeControls(page, []);
    const displayed = await page.locator('main section:visible').evaluateAll(async groups => {
        const rows = [];
        for (const group of groups) {
            const section = group.querySelector(':scope > h2').innerText;
            for (const label of group.querySelectorAll('dt, th[scope="row"]')) {
                const cell = label.nextElementSibling;
                const link = cell.querySelector('a');
                let attachment = null;
                if (link) {
                    if (!link.href.startsWith('blob:')) throw new Error('Review attachment is not a local blob');
                    const response = await fetch(link.href);
                    attachment = Array.from(new Uint8Array(await response.arrayBuffer()));
                }
                rows.push({ key: { label: label.innerText, sections: [section] },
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

async function readSectionValues(root, fields, terminal) {
    await observeControls(root, fields);
    const values = [];
    for (const field of fields) {
        const input = root.locator(field.control.logical.selector);
        const observed = await input.evaluate(async element => {
            const option = element instanceof HTMLSelectElement ? element.selectedOptions[0] : null;
            const file = element instanceof HTMLInputElement ? element.files?.[0] : null;
            return {
                type: element.type, value: element.value, valid: element.validity.valid,
                checked: ['checkbox', 'radio'].includes(element.type) ? element.checked : null,
                option: option ? { label: option.label, value: option.value } : null,
                file: file ? Array.from(new Uint8Array(await file.arrayBuffer())) : null,
            };
        });
        const { type, value, valid, checked, option, file } = observed;
        const attachment = file ? digest(Buffer.from(file)) : null;
        if (field.answerability === 'unknown') {
            if (checked !== null) assert.equal(checked, false, field.id);
            else assert.equal(value, '', field.id);
            assert.equal(attachment, null, field.id);
            if (field.required) assert.equal(valid, false, field.id);
        } else {
            assert.equal(valid, true, field.id);
            if (field.kind === 'file') {
                assert.equal(attachment, field.expected.sha256, field.id);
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
                      valid, checked, option, attachment_sha256: attachment });
    }
    return values;
}

async function driveSection(page, folder, fields, conditional, terminal) {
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
    const observation = { initial: await observeControls(root, before) };
    for (const field of fields) {
        const input = root.locator(field.control.logical.selector);
        if (field.answerability === 'unknown') {
            continue;
        } else if (field.kind === 'file') {
            await input.setInputFiles(path.join(folder, 'pdfs', 'resume.pdf'));
        } else if (field.kind === 'select') {
            assert.deepEqual(await input.selectOption({ value: field.expected.option_value }), [field.expected.option_value]);
            if (conditional?.trigger === field.id) {
                const added = fields.find(field => !conditional.before.includes(field.id));
                await root.locator(added.control.logical.selector).waitFor();
                observation.expanded = await observeControls(root, fields);
            }
        } else {
            await input.fill(field.expected.value);
            await input.blur();
        }
    }
    observation.native_after_entry = await readSectionValues(root, fields, terminal);
    return observation;
}

async function checkCase(browser, panel, testCase, result) {
    const folder = path.join(panel, testCase.id);
    const archive = path.join(folder, 'source-page', 'archive');
    const manifestBytes = await fs.readFile(path.join(archive, 'replay.json'));
    const candidateBytes = await fs.readFile(path.join(folder, 'candidate.private.json'));
    assert.equal(digest(manifestBytes), testCase.input_manifest_sha256);
    assert.equal(digest(candidateBytes), testCase.candidate_snapshot_sha256);
    const manifest = parse(manifestBytes);
    const origin = 'https://' + testCase.id + '.fixture.invalid';
    assert.equal(manifest.entry_url, origin + '/apply');
    const resources = new Map();
    const filenames = new Map([
        [manifest.entry_url, 'index.html'],
        [origin + '/contact', 'contact.html'],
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
        const expected = testCase.expected_fields;
        const sections = testCase.workflow.sections;
        const expectedNavigation = [manifest.entry_url];
        for (const [index, ids] of sections.entries()) {
            if (index > 0) await page.locator('#next').click();
            const fields = ids.map(id => expected.find(field => field.id === id));
            const conditional = testCase.workflow.conditional_steps?.find(step => step.section === index + 1);
            const observation = await driveSection(page, folder, fields, conditional, testCase.workflow.terminal);
            const logical = fields[0].control.logical;
            if (index === 0) Object.assign(result, observation);
            else {
                (result.additional_sections ??= []).push(observation);
                expectedNavigation.push(logical.document_url);
            }
            for (const scope of logical.scopes) expectedNavigation.push(scope.document_url);
        }
        const review = page.locator('#review');
        const terminal = testCase.workflow.terminal;
        if (terminal.kind === 'manual_review') {
            assert.equal(await review.isDisabled(), true);
            const unknownRequired = expected.filter(field => field.required && field.answerability === 'unknown');
            assert.equal(await page.locator('input:required:invalid').count(), unknownRequired.length);
        } else {
            await review.click();
            await page.waitForURL(origin + '/review');
            result.review = await verifyReview(page, testCase);
            expectedNavigation.push(origin + '/review');
        }
        assert.equal(digest(page.url()), terminal.document_url_sha256);
        assert.deepEqual(result.navigation, expectedNavigation);
        assert.deepEqual(blocked, []);
        assert.deepEqual(errors, []);
        const screenshot = await page.screenshot({ timeout: 5000 });
        await fs.writeFile(path.join(folder, 'preflight-terminal.png'), screenshot, { flag: 'wx' });
        result.terminal_sha256 = digest(screenshot);
    } finally {
        await context.close();
    }
}

async function main() {
    const [panelDir, executablePath, playwright] = process.argv.slice(2);
    assert.ok(panelDir && executablePath && playwright, 'Supply a frozen panel, Chromium and playwright-core');
    const panel = await fs.realpath(panelDir);
    const target = await fs.realpath(path.join(__dirname, '..', 'target'));
    assert.equal(path.dirname(panel), target);
    assert.ok(path.basename(panel).startsWith('form-development-panel-'));
    const corpusBytes = await fs.readFile(path.join(panel, 'corpus.private.json'));
    const corpus = parse(corpusBytes);
    const expectedCases = ['packet', 'membership', 'locality'];
    assert.ok([1, 2, 3].includes(corpus.revision));
    if (corpus.revision >= 2) expectedCases.push('framed-contact', 'staged-contact', 'retention-consent');
    if (corpus.revision >= 3) expectedCases.push('formatted-telephone', 'confirmed-email', 'unconfirmed-availability');
    assert.deepEqual(corpus.cases.map(item => item.id), expectedCases);
    const { chromium } = require(path.resolve(playwright));
    const browser = await chromium.launch({
        executablePath, headless: true, timeout: 10000,
        args: ['--disable-quic', '--host-resolver-rules=MAP * ~NOTFOUND'],
    });
    const receipt = { schema: 1, corpus_sha256: digest(corpusBytes), chromium_version: browser.version(), cases: [] };
    try {
        for (const testCase of corpus.cases) {
            const result = { case: testCase.id, family: testCase.family, passed: false };
            receipt.cases.push(result);
            try {
                await checkCase(browser, panel, testCase, result);
                result.passed = true;
            } catch (error) {
                result.error = String(error.message).slice(0, 4000);
            }
        }
    } finally {
        await browser.close();
    }
    const output = path.join(panel, 'browser-preflight.private.json');
    await fs.writeFile(output, JSON.stringify(receipt, null, 2) + '\n', { flag: 'wx' });
    console.log(output);
    process.exitCode = receipt.cases.every(item => item.passed) ? 0 : 1;
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
