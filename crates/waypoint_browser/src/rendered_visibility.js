// One fresh read of a document's native controls or labels. CDP supplies
// element handles as arguments. Page text never becomes JavaScript source.
function readRenderedNodes(inspectInactiveContainer, inventoryLimit, paths, linkText, ...rest) {
  function visibility(subject) {
    if (!subject.isConnected) return null;
    const visibleNode = subject instanceof HTMLInputElement && subject.type === 'file' ? subject.parentElement : subject;
    if (!visibleNode) return null;
    /*RECORDED_TAB_SCOPE*/
    const style = getComputedStyle(visibleNode);
    let needsReview = false, outsideScrollArea = false, dialogObscured = false;
    const rect = visibleNode.getBoundingClientRect();
    const form = inspectInactiveContainer && (subject instanceof HTMLInputElement || subject instanceof HTMLSelectElement || subject instanceof HTMLTextAreaElement) ? subject.form : null;
    let inactiveContainer = null;
    let left = rect.left, right = rect.right, top = rect.top, bottom = rect.bottom;
    for (let node = visibleNode, depth = 0; node; node = node.parentElement) {
        if (++depth > 64) return null;
        const ancestorStyle = getComputedStyle(node);
        if (form && ancestorStyle.display === 'none' && node.contains(form)) {
            const inactive = node instanceof HTMLDialogElement ? !node.open :
                node.matches('[role="tabpanel" i]') && recordedInactiveTabPanel(node, inventoryLimit);
            if (inactive) inactiveContainer = node;
        }
        if (Number(ancestorStyle.opacity) === 0) needsReview = true;
        if (node !== visibleNode) {
            const box = node.getBoundingClientRect();
            const centerX = (rect.left + rect.right) / 2, centerY = (rect.top + rect.bottom) / 2;
            if (['auto', 'scroll'].includes(ancestorStyle.overflowX) && (centerX < box.left + node.clientLeft || centerX >= box.left + node.clientLeft + node.clientWidth)) outsideScrollArea = true;
            if (['auto', 'scroll'].includes(ancestorStyle.overflowY) && (centerY < box.top + node.clientTop || centerY >= box.top + node.clientTop + node.clientHeight)) outsideScrollArea = true;
            if (['hidden', 'clip'].includes(ancestorStyle.overflowX)) {
                left = Math.max(left, box.left + node.clientLeft);
                right = Math.min(right, box.left + node.clientLeft + node.clientWidth);
            }
            if (['hidden', 'clip'].includes(ancestorStyle.overflowY)) {
                top = Math.max(top, box.top + node.clientTop);
                bottom = Math.min(bottom, box.top + node.clientTop + node.clientHeight);
            }
        }
    }
    // A partly hidden answer cannot be visually reviewed in full.
    // Allow subpixel layout rounding without treating it as clipping.
    if (rect.width > 0 && rect.height > 0 && (right <= left || bottom <= top || left > rect.left + 0.5 || right < rect.right - 0.5 || top > rect.top + 0.5 || bottom < rect.bottom - 0.5)) needsReview = true;
    // Hit-test only an in-viewport center. Offscreen and unscrolled controls
    // are checked again after focusing or scrolling.
    const x = (rect.left + rect.right) / 2, y = (rect.top + rect.bottom) / 2;
    if (!needsReview && !outsideScrollArea && (subject instanceof HTMLTextAreaElement || subject instanceof HTMLSelectElement || (subject instanceof HTMLInputElement && subject.type !== 'file') || subject.isContentEditable) && rect.width > 0 && rect.height > 0 && x >= 0 && y >= 0 && x < innerWidth && y < innerHeight) {
        const root = visibleNode.getRootNode();
        // Chromium rounds fractional hit-test coordinates. A center less
        // than half a pixel from the viewport edge can round outside it.
        // Sample an interior viewport pixel, still inside the control.
        const hitX = Math.min(x, innerWidth - 1), hitY = Math.min(y, innerHeight - 1);
        const hit = hitX >= rect.left && hitX < rect.right && hitY >= rect.top && hitY < rect.bottom && typeof root.elementFromPoint === 'function' ? root.elementFromPoint(hitX, hitY) : null;
        if (!hit || (hit !== visibleNode && !visibleNode.contains(hit))) { needsReview = true; dialogObscured = !!hit?.closest('[role="dialog" i], dialog, [aria-modal="true" i]'); }
    }
    const visible = visibleNode.getClientRects().length > 0 && style.visibility !== 'hidden' && style.visibility !== 'collapse' && !needsReview;
    const parts = []; let current = subject;
    while (current && current.nodeType === 1) {
        if (parts.length >= 64 || !current.localName) return null;
        let position = 1, sibling = current.previousElementSibling;
        while (sibling) { if (++position > 5000) return null; sibling = sibling.previousElementSibling; }
        parts.unshift(CSS.escape(current.localName) + ':nth-child(' + position + ')');
        current = current.parentElement;
    }
    const path = parts.join(' > ');
    // Named radios in the document share a native group by form owner,
    // including when all members have no owner. Keep other trees separate.
    const tree = subject.getRootNode();
    let formIndex = null;
    if (subject instanceof HTMLInputElement || subject instanceof HTMLSelectElement || subject instanceof HTMLTextAreaElement || subject instanceof HTMLButtonElement) {
        const owner = subject.form;
        if (owner !== null) {
            const forms = tree === subject.ownerDocument ? tree.forms : tree.querySelectorAll('form');
            formIndex = Array.prototype.indexOf.call(forms, owner);
            if (formIndex < 0) return null;
        }
    }
    const radioScope = subject instanceof HTMLInputElement && subject.type === 'radio' && tree === subject.ownerDocument
        ? (formIndex === null ? 0 : formIndex + 1) : -1;
    const nativeDisabled = subject.matches(':disabled');
    const nativeReadOnly = (subject instanceof HTMLInputElement || subject instanceof HTMLTextAreaElement) &&
        subject.hasAttribute('readonly') && subject.willValidate === false;
    const available = !nativeDisabled && subject.readOnly !== true && !subject.closest('[aria-disabled="true" i], [aria-readonly="true" i]');
    let inactiveForm = false;
    if (!visible && inactiveContainer && !subject.getClientRects().length) {
        // Use the native collection even when a control named "elements"
        // shadows the form property. Explicit references cover submitters
        // such as image inputs that the collection excludes.
        const elements = Object.getOwnPropertyDescriptor(HTMLFormElement.prototype, 'elements')?.get?.call(form);
        const id = Element.prototype.getAttribute.call(form, 'id');
        const root = Node.prototype.getRootNode.call(form);
        if (elements && elements.length <= inventoryLimit &&
            Array.prototype.every.call(elements, control => inactiveContainer.contains(control)) &&
            (!id || (id.length <= 4096 && !id.includes('\0')))) {
            const references = id ? root.querySelectorAll('[form=' + CSS.escape(id) + ']') : [];
            inactiveForm = references.length <= inventoryLimit &&
                Array.prototype.every.call(references, control => inactiveContainer.contains(control));
        }
    }
    return path.length <= 4096 ? {visible, path, available, nativeDisabled, nativeReadOnly, formIndex, radioScope, needsReview, dialogObscured, inactiveForm} : null;
  }
  /*BOXLESS_READER*/
  function caption(subject, controlPath, readable) {
    if (!subject.isConnected || subject.tagName !== 'LABEL') return null;
    if (!subject.control || subject.control !== subject.getRootNode().querySelector(controlPath)) return {associated:false};
    if (!readable) return {associated:true};
    const boxless = getComputedStyle(subject).display === 'contents';
    const walker = document.createTreeWalker(subject, NodeFilter.SHOW_TEXT), parts = [];
    let text = walker.nextNode(), count = 0, size = 0;
    while (text) {
        if (++count > 512) return {associated:true};
        let parent = text.parentElement, visible = !!parent;
        for (let depth = 0; visible && parent; depth++, parent = parent.parentElement) {
            if (depth > 64 || ['INPUT','TEXTAREA','SELECT','BUTTON','SCRIPT','STYLE','TEMPLATE','NOSCRIPT'].includes(parent.tagName) || (parent.getAttribute('aria-hidden') || '').toLowerCase() === 'true') { visible = false; break; }
            const style = getComputedStyle(parent);
            if (style.visibility === 'hidden' || style.visibility === 'collapse' || Number(style.opacity) === 0 || (style.display !== 'contents' && !parent.getClientRects().length)) { visible = false; break; }
            if (boxless && (['hidden','clip'].includes(style.overflowX) || ['hidden','clip'].includes(style.overflowY))) return {associated:true};
            if (parent === subject) break;
        }
        if (visible) { const value = text.nodeValue || ''; size += value.length; if (size > 2000) return {associated:true}; parts.push(value); }
        text = walker.nextNode();
    }
    const value = parts.join(' ').trim().replace(/\s+/g,' ');
    return {associated:true,text:value && value.length <= 500 ? value : null};
  }

  const entries = [];
  for (let i = 0; i <= rest.length; i++) {
    const subject = i === 0 ? this : rest[i - 1];
    if (subject.ownerDocument !== this.ownerDocument) return null;
    const state = visibility(subject);
    if (linkText) {
      // innerText alone returns the raw content of non-rendered elements.
      // Check the element and its text-bearing descendants before comparing.
      const readable = element => element instanceof HTMLElement &&
        element.checkVisibility({opacityProperty:true, visibilityProperty:true, contentVisibilityAuto:true}) &&
        !element.closest('[hidden], [inert], [aria-hidden="true" i]');
      let ok = state?.visible && state.available && readable(subject);
      if (ok) {
        const walker = document.createTreeWalker(subject, NodeFilter.SHOW_TEXT);
        for (let text = walker.nextNode(); text; text = walker.nextNode()) {
          if (text.data.trim() && !readable(text.parentElement)) { ok = false; break; }
        }
      }
      const value = ok ? subject.innerText : null;
      entries[i] = value && value.length <= 2048 ? value : null;
    } else if (paths === null || !state) {
      entries[i] = state;
    } else {
      const readable = state.visible || boxlessTextRootVisible(subject);
      entries[i] = {state, caption: caption(subject, paths[i], readable)};
    }
  }
  return entries;
}
