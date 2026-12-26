// Executed on the resolved native control. Read and compare the reviewed
// identity inside the same browser call that changes the selection.
function singleChoice(label, action, reviewed) {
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
    if (!apply && !visible(this)) return false;
    if (this instanceof HTMLInputElement && this.hasAttribute('list')) {
        if (reviewed || action === 'preview') return false;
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

    const usable = () => this instanceof HTMLSelectElement && !this.multiple && !this.matches(':disabled')
        && this.isConnected && !this.closest(restricted);
    if (!usable()) return false;
    const enabled = o => !o.closest(restricted) && !o.disabled
        && !(o.parentElement && o.parentElement.tagName === 'OPTGROUP' && o.parentElement.disabled);
    const normalize = text => text.trim().replace(/\s+/g, ' ').toLowerCase();
    const options = Array.from(this.options);
    const matches = options.filter(o => normalize(o.label) === normalize(label) && enabled(o));
    if (matches.length !== 1) return false;
    const chosen = matches[0];
    if (options.filter(o => o.value === chosen.value).length !== 1) return false;
    if (action === 'preview' || reviewed) {
        if (!chosen.value || options.length > 1000 || chosen.label.length > 500 || chosen.value.length > 500)
            return false;
        if (action === 'preview') return {index: chosen.index, label: chosen.label, value: chosen.value};
        if (chosen.index !== reviewed.index || chosen.label !== reviewed.label || chosen.value !== reviewed.value
            || this.value !== '') return false;
    }
    const values = options.map(o => o.value), labels = options.map(o => o.label);
    if (apply) {
        this.value = chosen.value;
        notify();
    }
    return usable() && this.selectedOptions.length === 1 && this.selectedOptions[0] === chosen
        && this.options.length === options.length && Array.from(this.options).every(
            (o, i) => o === options[i] && o.value === values[i] && o.label === labels[i])
        && enabled(chosen) && this.validity.valid;
}
