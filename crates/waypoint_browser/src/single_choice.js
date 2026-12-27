/**
 * Check the resolved control and its current choices in the same call that
 * changes the selection. Only apply dispatches input and change events.
 * @param {string|string[]|null} label Requested caption(s), or null for a catalog check.
 * @param {"catalog"|"preview"|"apply"|"verify"} action Operation on the resolved control.
 * @param {object|null} [reviewed] Single option identity required for a reviewed write.
 * @returns {boolean|object|null} Preview identity or success. Catalog returns false
 * for a pending empty menu and null when its state is no longer verifiable.
 */
function nativeChoice(label, action, reviewed) {
    const apply = action === 'apply';
    const restricted = '[aria-disabled="true" i], [aria-readonly="true" i]';
    const visible = node => {
        if (!node.getClientRects().length) return false;
        for (let item = node, depth = 0; item; item = item.parentElement) {
            if (++depth > 64) return false;
            const style = getComputedStyle(item);
            if (style.visibility === 'hidden' || style.visibility === 'collapse' || Number(style.opacity) === 0)
                return false;
        }
        return true;
    };
    const notify = () => {
        this.dispatchEvent(new Event('input', {bubbles: true}));
        this.dispatchEvent(new Event('change', {bubbles: true}));
    };
    const catalog = action === 'catalog';
    if (catalog && !(this instanceof HTMLSelectElement)) return null;
    if (!visible(this)) return catalog ? null : false;
    if (this instanceof HTMLInputElement && this.hasAttribute('list')) {
        if (typeof label !== 'string' || reviewed || action === 'preview') return false;
        const input = this, root = input.getRootNode(), list = input.list, listId = input.getAttribute('list');
        const safe = () => input.isConnected && !input.matches(':disabled') && !input.readOnly
            && !input.closest(restricted) && ['text', 'search', 'email', 'tel', 'url'].includes(input.type)
            && !input.hasAttribute('role') && !input.hasAttribute('aria-autocomplete') && !input.multiple
            && list instanceof HTMLDataListElement && list.isConnected && !list.closest(restricted)
            && input.list === list && root.querySelectorAll('#' + CSS.escape(listId)).length === 1;
        if (!safe()) return false;
        const options = Array.from(list.options);
        const excluded = o => o.disabled || o.closest('optgroup[disabled], ' + restricted);
        if (!options.length || options.length > 100 || options.some(o => excluded(o)
            || (!o.hasAttribute('value') && (o.childNodes.length !== 1
                || o.firstChild.nodeType !== Node.TEXT_NODE || o.firstChild.data !== o.value))
            || !o.value || o.value.length > 200 || o.value.trim() !== o.value)) return false;
        const values = options.map(o => o.value);
        if (new Set(values.map(v => v.toLowerCase())).size !== values.length) return false;
        const matches = options.filter(o => o.value.toLowerCase() === label.toLowerCase());
        if (matches.length !== 1) return false;
        const chosen = matches[0];
        if (apply) {
            Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, chosen.value);
            notify();
        }
        return safe() && input.validity.valid && input.value === chosen.value && list.options.length === options.length
            && Array.from(list.options).every((o, i) => o === options[i] && !excluded(o) && o.value === values[i]);
    }

    const multiple = Array.isArray(label);
    if (multiple && (!label.length || reviewed || action === 'preview')) return false;
    const excluded = '[hidden],[inert],[aria-hidden="true" i],' + restricted;
    const usable = () => this instanceof HTMLSelectElement && this.multiple === multiple
        && !this.matches(':disabled') && this.isConnected && !this.closest(excluded);
    if (!usable()) return catalog ? null : false;
    // A closed native menu can give all its options empty rectangles.
    // Check explicit suppression on the option and its group instead.
    const enabled = option => {
        if (option.matches(':disabled') || option.closest('optgroup[disabled],' + excluded)) return false;
        for (let node = option; node && node !== this; node = node.parentElement) {
            const style = getComputedStyle(node);
            if (style.display === 'none' || style.visibility !== 'visible' || Number(style.opacity) === 0)
                return false;
        }
        return true;
    };
    if (catalog) {
        if (this.selectedIndex !== -1 && !(this.required && this.validity.valueMissing)) return null;
        return Array.from(this.options).some(o => o.value !== '' && o.label.trim() && enabled(o));
    }
    const normalize = text => text.trim().replace(/\s+/g, ' ').toLowerCase();
    const requested = (multiple ? label : [label]).map(normalize);
    const wanted = new Set(requested);
    if (wanted.size !== requested.length || wanted.has('')) return false;
    const options = Array.from(this.options);
    const values = options.map(o => o.value), labels = options.map(o => o.label);
    const chosen = new Set(), codes = new Set(), duplicates = new Set();
    for (let i = 0; i < options.length; ++i) {
        // Count every code. Setting select.value may choose a hidden duplicate.
        if (codes.has(values[i])) duplicates.add(values[i]);
        codes.add(values[i]);
        if (wanted.has(normalize(labels[i])) && enabled(options[i])) chosen.add(options[i]);
    }
    if (chosen.size !== wanted.size) return false;
    for (const option of chosen) {
        if (duplicates.has(option.value) || !wanted.delete(normalize(option.label))) return false;
    }
    const [first] = chosen;
    if (action === 'preview' || reviewed) {
        if (!first.value || options.length > 1000 || first.label.length > 500 || first.value.length > 500)
            return false;
        if (action === 'preview') return {index:first.index, label:first.label, value:first.value};
        if (first.index !== reviewed.index || first.label !== reviewed.label
            || first.value !== reviewed.value || this.value !== '') return false;
    }
    if (apply) {
        if (multiple) {
            for (const option of options) option.selected = chosen.has(option);
        } else {
            this.value = first.value;
        }
        notify();
    }
    return usable() && visible(this) && this.validity.valid && this.selectedOptions.length === chosen.size
        && this.options.length === options.length && Array.from(this.options).every(
            (o, i) => o === options[i] && o.value === values[i] && o.label === labels[i]
                && o.selected === chosen.has(o) && (!o.selected || enabled(o)));
}
