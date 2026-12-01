function waypointFillNativeCalendar(value, expectedType) {
    const available = () => this.isConnected && this.tagName === 'INPUT'
        && this.type === expectedType && !this.matches(':disabled') && !this.readOnly
        && !this.closest('[aria-disabled="true" i], [aria-readonly="true" i]');
    if (!available()) return false;

    const previous = this.value;
    if (previous !== value) {
        const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
        set.call(this, value);
        if (this.value !== value || !this.validity.valid) {
            set.call(this, previous);
            return false;
        }
        this.dispatchEvent(new Event('input', {bubbles:true}));
        this.dispatchEvent(new Event('change', {bubbles:true}));
    }
    return available() && this.value === value && this.validity.valid;
}
