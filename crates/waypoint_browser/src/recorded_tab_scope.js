function recordedTabElement(root, id) {
    if (!id || id.length > 512 || /[\s\0]/.test(id)) return null;
    const nodes = root.querySelectorAll('#' + CSS.escape(id));
    return nodes.length === 1 ? nodes[0] : null;
}

function recordedTabRenders(node) {
    if (node.closest('[hidden], [inert], [aria-hidden="true" i]') ||
        !node.getClientRects().length || getComputedStyle(node).visibility !== 'visible') return false;
    for (let ancestor = node, depth = 0; ancestor; ancestor = ancestor.parentElement) {
        if (++depth > 64 || Number(getComputedStyle(ancestor).opacity) === 0) return false;
    }
    return true;
}

function recordedSelectedTab(tab, inventoryLimit) {
    if (!tab?.matches('[role="tab" i]')) return null;
    const list = tab.closest('[role="tablist" i]');
    const mode = list?.getAttribute('aria-multiselectable');
    if (!list || list.hasAttribute('aria-owns') || (mode !== null && mode !== 'false')) return null;
    const candidates = list.querySelectorAll('[role="tab" i]');
    if (candidates.length > inventoryLimit) return null;
    let selected = null;
    for (const candidate of candidates) {
        if (candidate.closest('[role="tablist" i]') !== list) continue;
        const state = candidate.getAttribute('aria-selected');
        if (state === 'false') continue;
        if (state !== 'true' || selected) return null;
        selected = candidate;
    }
    const root = Node.prototype.getRootNode.call(tab);
    if (!selected || recordedTabElement(root, selected.id) !== selected || !recordedTabRenders(selected)) return null;
    const active = recordedTabElement(root, selected.getAttribute('aria-controls')?.trim());
    if (!active?.matches('[role="tabpanel" i]') ||
        recordedTabElement(root, active.getAttribute('aria-labelledby')?.trim()) !== selected ||
        !recordedTabRenders(active)) return null;
    return {selected, active};
}

function recordedInactiveTabPanel(panel, inventoryLimit) {
    const root = Node.prototype.getRootNode.call(panel);
    const tab = recordedTabElement(root, panel.getAttribute('aria-labelledby')?.trim());
    if (!tab?.matches('[role="tab" i]') || tab.getAttribute('aria-selected') !== 'false' ||
        recordedTabElement(root, tab.getAttribute('aria-controls')?.trim()) !== panel ||
        !recordedTabRenders(tab)) return false;
    const selection = recordedSelectedTab(tab, inventoryLimit);
    return !!selection && selection.active !== panel;
}
