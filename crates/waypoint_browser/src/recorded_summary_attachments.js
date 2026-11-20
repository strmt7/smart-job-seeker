(async (inspect, checks) => {
  const indices = checks.map(check => check.row);
  const before = inspect(indices);
  if (before.result.incomplete) return null;

  function linkFor(capture, { row, file }) {
    const value = capture.selected[row]?.at(-1);
    if (!value || capture.result.rows[row]?.answer.value.trim() !== file.name) return null;
    const links = value.querySelectorAll('a[href]');
    if (links.length !== 1) return null;
    const link = links[0];
    if (!link.checkVisibility({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true })
        || link.closest('[aria-hidden="true" i], [inert]') || link.innerText.trim() !== file.name) return null;
    const url = URL.parse(link.href);
    if (!url || location.protocol !== 'https:' || url.protocol !== 'blob:' || url.origin !== location.origin
        || url.search || url.hash) return null;
    return { link, href: url.href };
  }

  const links = checks.map(check => linkFor(before, check));
  const deadline = AbortSignal.timeout(5000);
  const statuses = [];
  for (let index = 0; index < checks.length; index++) {
    const binding = links[index];
    if (!binding) { statuses.push('unavailable'); continue; }
    const { file } = checks[index];
    try {
      // An exact same-origin blob URL addresses a browser-local immutable Blob.
      const response = await fetch(binding.href, { credentials: 'omit', redirect: 'error', signal: deadline });
      const length = response.headers.get('content-length');
      const measured = response.ok && length !== null && /^\d+$/u.test(length);
      if (!measured || Number(length) !== file.size) {
        await response.body?.cancel();
        statuses.push(measured ? 'different' : 'unavailable');
        continue;
      }
      const bytes = await response.arrayBuffer();
      if (bytes.byteLength !== file.size) { statuses.push('different'); continue; }
      const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
      const sha256 = Array.from(digest, value => value.toString(16).padStart(2, '0')).join('');
      statuses.push(sha256 === file.sha256 ? 'verified' : 'different');
    } catch {
      statuses.push('unavailable');
    }
  }

  const after = inspect(indices);
  if (JSON.stringify(before.result) !== JSON.stringify(after.result)) return null;
  for (let index = 0; index < checks.length; index++) {
    const check = checks[index];
    const binding = links[index];
    const current = linkFor(after, check);
    const first = before.selected[check.row];
    const last = after.selected[check.row];
    if (!first || !last || first.length !== last.length || first.some((node, i) => node !== last[i])
        || binding?.link !== current?.link || binding?.href !== current?.href) return null;
  }
  return { native: after.result, statuses };
})
