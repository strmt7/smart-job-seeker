function boxlessTextRootVisible(subject) {
    if (!subject.isConnected || getComputedStyle(subject).display !== 'contents') return false;
    let node = subject;
    for (let depth = 0; node; depth++, node = node.parentElement) {
        if (depth > 64) return false;
        const style = getComputedStyle(node);
        if (style.visibility === 'hidden' || style.visibility === 'collapse' || Number(style.opacity) === 0 ||
            ['hidden','clip'].includes(style.overflowX) || ['hidden','clip'].includes(style.overflowY) ||
            (style.display !== 'contents' && !node.getClientRects().length)) return false;
    }
    return true;
}
