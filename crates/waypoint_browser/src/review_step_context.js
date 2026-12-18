function(limit) {
    // Read semantic workflow indicators only. Page-wide text would change on
    // every keystroke, validation message or progress announcement.
    // A shadow root owns its selectors and ID references. Its document owns
    // the tree walker, including when that document belongs to an iframe.
    const doc = this.ownerDocument || this;
    const markers = this.querySelectorAll(
        '[aria-current="step" i], [role="tab" i][aria-selected="true" i], ' +
        'form[aria-describedby], [role="form" i][aria-describedby]'
    );
    if (markers.length > limit) return null;
    const visible = node => {
        let depth = 0;
        for (let el = node; el; el = el.parentElement) {
            if (++depth > 64) throw new Error('Step ancestry exceeds inspection budget');
            if (el.isContentEditable || el.matches('[hidden],[aria-hidden="true" i],script,style,template,noscript,' +
                'input,textarea,select,[role="textbox" i],progress,[role="progressbar" i],[role="status" i],[role="timer" i]')) return false;
            const style = getComputedStyle(el);
            if (style.visibility !== 'visible' || Number(style.opacity) === 0 ||
                (style.display !== 'contents' && !el.getClientRects().length)) return false;
        }
        return true;
    };
    const normalize = value => (value || '').trim().replace(/\s+/g, ' ');
    let remaining = 2048;
    const text = node => {
        const walker = doc.createTreeWalker(node, NodeFilter.SHOW_TEXT);
        const parts = [];
        for (let child; (child = walker.nextNode());) {
            if (--remaining < 0 || child.length > 4096) return null;
            if (visible(child.parentElement)) parts.push(child.nodeValue);
        }
        return normalize(parts.join(' '));
    };
    const result = [];
    let size = 0;
    for (const marker of markers) {
        if (!visible(marker)) continue;
        const attr = name => normalize(marker.getAttribute(name));
        const active = attr('aria-current').toLowerCase() === 'step';
        const tab = attr('role').toLowerCase() === 'tab';
        if (!active && tab) {
            const panel = this.getElementById(attr('aria-controls'));
            if (!panel?.querySelector('form,input,textarea,select,[role="form" i]')) continue;
        }
        const label = active || tab ? text(marker) : '';
        if (label === null) return null;
        const row = [active, tab, marker.id, attr('aria-posinset'), attr('aria-controls'), attr('aria-label'), label];
        for (const key of ['aria-labelledby','aria-describedby']) {
            const ids = attr(key);
            if (ids.length > 2048) return null;
            row.push(ids);
            if (!ids) continue;
            for (const id of ids.split(' ')) {
                if (--remaining < 0) return null;
                const node = this.getElementById(id);
                const value = node && visible(node) ? text(node) : '';
                if (value === null) return null;
                row.push(value);
            }
        }
        size += JSON.stringify(row).length;
        if (size > 16384) return null;
        result.push(row);
    }
    return result;
}
