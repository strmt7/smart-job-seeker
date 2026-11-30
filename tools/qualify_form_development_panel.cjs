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
            if (element instanceof HTMLInputElement && element.type === 'file') kind = 'file';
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
    for (const item of manifest.resources) {
        assert.ok(item.url === manifest.entry_url || item.url === origin + '/review');
        assert.match(item.body_file, /^(index|review)\.html$/);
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
        const [conditional] = testCase.workflow.conditional_steps ?? [];
        const initial = conditional ? expected.filter(field => conditional.before.includes(field.id)) : expected;
        result.initial = await observeControls(page, initial);
        const review = page.locator('#review');
        for (const field of expected) {
            const input = page.locator(field.control.logical.selector);
            if (field.answerability === 'unknown') {
                assert.equal(await input.inputValue(), '');
            } else if (field.kind === 'file') {
                await input.setInputFiles(path.join(folder, 'pdfs', 'resume.pdf'));
            } else if (field.kind === 'select') {
                assert.deepEqual(await input.selectOption({ label: field.expected.value }), [field.expected.option_value]);
                if (conditional?.trigger === field.id) {
                    const added = expected.find(field => !conditional.before.includes(field.id));
                    await page.locator(added.control.logical.selector).waitFor();
                    result.expanded = await observeControls(page, expected);
                }
            } else {
                await input.fill(field.expected.value);
                assert.equal(await input.inputValue(), field.expected.value);
            }
        }
        const terminal = testCase.workflow.terminal;
        if (terminal.kind === 'manual_review') {
            assert.equal(await review.isDisabled(), true);
            assert.equal(await page.locator('input:required:invalid').count(), 1);
        } else {
            await review.click();
            await page.waitForURL(origin + '/review');
            result.review = await verifyReview(page, testCase);
        }
        assert.equal(digest(page.url()), terminal.document_url_sha256);
        assert.deepEqual(result.navigation, terminal.kind === 'manual_review'
            ? [manifest.entry_url] : [manifest.entry_url, origin + '/review']);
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
    assert.deepEqual(corpus.cases.map(item => item.id), ['packet', 'membership', 'locality']);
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
