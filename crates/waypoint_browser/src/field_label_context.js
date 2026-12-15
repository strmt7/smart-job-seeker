/**
 * Reads the rendered context of one connected control without changing the page.
 * @this {Element} Native or recorded control to inspect.
 * @param {boolean} [tightFileLabels=false] Use the native file chooser's text ranges for visible labels.
 * @param {boolean} [projectInline=true] Translate verified same-origin frame bounds to the top viewport.
 * @param {'native'|'recorded'|'caption'} [mode='native'] Select native bounds, recorded label and section bounds, or an inferred select caption.
 * @returns {object|string|null} Observed bounds and viewport, an unavailable marker, an inferred caption, or null when the requested view cannot be verified.
 */
function waypointFieldLabelContext(tightFileLabels = false, projectInline = true, mode = 'native') {
    // Fixed read-only geometry query. No field values, expected labels, model
    // instructions, scrolling, focus or page mutation enter this operation.
    if (!this.isConnected || typeof tightFileLabels !== 'boolean' || typeof projectInline !== 'boolean'
        || !['native', 'recorded', 'caption'].includes(mode)) return null;
    // The native file-detail caller starts with rendered text ranges. Other
    // controls keep the element crop when it fits the detail budget.
    if (tightFileLabels && (this.localName !== 'input' || this.type !== 'file')) return null;
    const control = this.getBoundingClientRect();
    const root = this.getRootNode(), labels = new Set(), controlRegion = {element:this, rect:control};
    const references = element => {
        const raw = element.getAttribute('aria-labelledby');
        if (raw === null) return [];
        const ids = raw.trim().split(/\s+/).filter(Boolean);
        if (!ids.length || ids.length > 16 || raw.length > 512 || new Set(ids).size !== ids.length) return null;
        const elements = [];
        for (const id of ids) {
            const found = root.querySelectorAll('#' + CSS.escape(id));
            if (found.length !== 1) return null;
            elements.push(found[0]);
        }
        return elements;
    };
    const referencedLabels = references(this);
    if (!referencedLabels) return null;
    for (const label of referencedLabels) labels.add(label);
    if (this.labels) {
        if (this.labels.length > 16) return null;
        for (const label of this.labels) labels.add(label);
    }
    const adjacentSelectCaption = () => {
        if (!(this instanceof HTMLSelectElement) || this.multiple || this.size > 1
            || this.hasAttribute('aria-label') || this.hasAttribute('aria-labelledby')) return null;
        const controls = 'a[href],input:not([type="hidden" i]),textarea,select,button,[contenteditable]:not([contenteditable="false" i]),[role="button" i],[role="combobox" i],[role="listbox" i],[role="textbox" i],[role="radio" i],[role="checkbox" i]';
        const interactive = 'label,a,button,input,select,textarea,[role],[tabindex],[contenteditable]';
        let branch = this;
        for (let depth = 0; depth < 4; depth++) {
            const parent = branch.parentElement;
            if (!parent || ['FORM', 'FIELDSET', 'SECTION', 'BODY'].includes(parent.tagName)
                || parent.children.length > 20 || parent.childNodes.length > 64) return null;
            const fields = parent.querySelectorAll(controls);
            if (fields.length !== 1 || fields[0] !== this || Array.from(parent.childNodes)
                .some(node => node.nodeType === Node.TEXT_NODE && node.textContent.trim())) return null;
            let caption = null;
            for (const sibling of parent.children) {
                if (sibling === branch || !sibling.getClientRects().length) continue;
                const style = getComputedStyle(sibling);
                if (style.visibility !== 'visible' || Number(style.opacity) === 0
                    || sibling.getAttribute('aria-hidden') === 'true') continue;
                const text = (sibling.innerText || '').trim().replace(/\s+/g, ' ');
                if (!text) continue;
                if (caption || sibling !== branch.previousElementSibling || sibling.matches(interactive)
                    || sibling.querySelector(interactive) || text.length > 500) return null;
                const box = measure(textRegions([sibling], false), 'inferred-caption');
                if (!box || !measure([controlRegion], 'inferred-caption')) return null;
                // Limit the distance from the caption to the near edge of the
                // control. Responsive width alone says nothing about the pairing.
                const side = Math.min(box.bottom, control.bottom) > Math.max(box.top, control.top)
                    && ((box.right <= control.left && control.left - box.left <= 704)
                        || (control.right <= box.left && box.right - control.right <= 704));
                const above = box.bottom <= control.top && control.top - box.top <= 384
                    && Math.min(box.right, control.right) > Math.max(box.left, control.left);
                if (!(side || above) || box.right - box.left > 704 || box.bottom - box.top > 384) return null;
                caption = {element:sibling, text};
            }
            if (caption) return caption;
            branch = parent;
        }
        return null;
    };
    const textRegions = (included = labels, withControl = true) => {
        const regions = withControl ? [controlRegion] : [];
        let nodes = 0, rects = 0, characters = 0;
        for (const label of included) {
            const walker = document.createTreeWalker(label, NodeFilter.SHOW_ALL);
            let node = label, found = false;
            do {
                if (++nodes > 512) return null;
                if (node.nodeType === Node.ELEMENT_NODE) {
                    // Generated labels cannot be bounded through text ranges.
                    // Keep their original primary image; do not invent a crop.
                    for (const pseudo of ['::before', '::after']) {
                        const content = getComputedStyle(node, pseudo).content;
                        if (!['none', 'normal', '""', "''"].includes(content)) return null;
                    }
                }
                if (node.nodeType !== Node.TEXT_NODE) continue;
                characters += node.textContent.length;
                if (characters > 8192 || !node.parentElement) return null;
                if (!node.textContent.trim()) continue;
                const range = document.createRange(); range.selectNodeContents(node);
                const bounds = Array.from(range.getClientRects());
                if (!bounds.length) return null;
                for (const rect of bounds) {
                    if (++rects > 128 || !(rect.width > 0 && rect.height > 0)) return null;
                    regions.push({element:node.parentElement, rect});found = true;
                }
            } while ((node = walker.nextNode()));
            if (!found) return null;
        }
        return regions;
    };
    const measure = (regions, geometry) => {
        if (!regions) return null;
        const paintedText = geometry !== 'elements';
        const inferredCaption = geometry === 'inferred-caption';
        let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
        for (const region of regions) {
            const element = region.element || region;
            const rect = region.rect || element.getBoundingClientRect();
            if (!(rect.width > 0 && rect.height > 0)) return null;
            let parent = element, depth = 0, clientClip = false;
            while (parent && depth++ < 128) {
                const style = getComputedStyle(parent), bounds = parent.getBoundingClientRect();
                if (style.display === 'none' || style.visibility !== 'visible' || Number(style.opacity) === 0) return null;
                if (paintedText && (style.clipPath !== 'none' || style.clip !== 'auto' || style.contentVisibility === 'hidden')) return null;
                if (inferredCaption && ((style.maskImage && style.maskImage !== 'none')
                    || parent.getAttribute('aria-hidden') === 'true')) return null;
                const paintContainment = style.display !== 'contents' && /(?:^|\s)(paint|strict|content)(?:\s|$)/.test(style.contain);
                const clipX = paintContainment || /^(hidden|clip|scroll|auto)$/.test(style.overflowX);
                const clipY = paintContainment || /^(hidden|clip|scroll|auto)$/.test(style.overflowY);
                let clip = bounds;
                if ((inferredCaption || paintContainment) && (clipX || clipY) && !(region === controlRegion && parent === element)) {
                    if ((paintContainment || style.overflowX === 'clip' || style.overflowY === 'clip')
                        && style.overflowClipMargin !== '0px') return null;
                    // Overflow clips the contents inside the border and scrollbars.
                    const x = bounds.left + parent.clientLeft, y = bounds.top + parent.clientTop;
                    clip = {left:x, top:y, right:x + parent.clientWidth, bottom:y + parent.clientHeight};
                    clientClip = true;
                }
                // CSSOM client dimensions are unscaled. A transformed clip needs
                // a separate projection before it can prove a caption is painted.
                if (clientClip && (style.transform !== 'none' || style.perspective !== 'none'
                    || style.rotate !== 'none' || style.scale !== 'none' || Number(style.zoom) !== 1)) return null;
                if (clipX && (rect.left < clip.left || rect.right > clip.right)) return null;
                if (clipY && (rect.top < clip.top || rect.bottom > clip.bottom)) return null;
                // Clipping follows the rendered tree across slots and hosts.
                parent = parent.assignedSlot || parent.parentElement || parent.getRootNode().host || null;
            }
            if (parent) return null;
            left = Math.min(left, rect.left); top = Math.min(top, rect.top);
            right = Math.max(right, rect.right); bottom = Math.max(bottom, rect.bottom);
        }
        return {left, top, right, bottom};
    };
    const adjacent = labels.size === 0 && mode !== 'native' ? adjacentSelectCaption() : null;
    if (mode === 'caption') return adjacent?.text ?? null;
    if (adjacent) labels.add(adjacent.element);
    if (!labels.size) return {unavailable:true};
    const captions = [];
    const directLabels = new Set(labels);
    let captionsAvailable = true;
    let ancestor = this.parentElement, depth = 0;
    while (ancestor && depth++ < 64) {
        const fieldset = ancestor.localName === 'fieldset';
        const role = ancestor.getAttribute('role')?.toLowerCase();
        // Include explicit region and section names from the form inventory.
        // A nearby unlinked heading is not an associated caption.
        const section = role === 'region' || (ancestor.localName === 'section' && role === undefined);
        if (fieldset || section || role === 'group' || role === 'radiogroup') {
            const linked = references(ancestor);
            if (!linked) return null;
            let caption = linked;
            if (!linked.length) {
                // A name from an attribute has no source pixels. A legend
                // may still provide visible context on the original crop.
                if (ancestor.getAttribute('aria-label')?.trim()) captionsAvailable = false;
                if (fieldset) {
                    caption = Array.from(ancestor.children).filter(child => child.localName === 'legend');
                    if (caption.length > 1) return null;
                }
            }
            if (caption.length) {
                // An IDREF list names one group. Keep its visible parts in
                // the same section box and reject reused caption elements.
                for (const element of caption) {
                    if (labels.has(element)) captionsAvailable = false;
                    labels.add(element);
                }
                captions.unshift(caption);
            }
        }
        ancestor = ancestor.parentElement;
    }
    if (ancestor || labels.size > 24) return null;
    const wideFile = tightFileLabels && control.width > 704;
    if (wideFile) {
        // The extra width belongs to the control. The visible captions must
        // still fit the compact budget around the chooser's inline start.
        const painted = measure(textRegions(labels, false), 'text');
        const start = getComputedStyle(this).direction === 'rtl' ? control.right : control.left;
        if (!painted || Math.max(start, painted.right) - Math.min(start, painted.left) > 704) return null;
    }
    const widthLimit = adjacent || wideFile ? 1584 : 704;
    const fits = (box, width = widthLimit) =>
        box && box.left >= 0 && box.top >= 0 && box.right <= innerWidth && box.bottom <= innerHeight
        && box.right - box.left <= width && box.bottom - box.top <= 384;
    let capture = tightFileLabels || adjacent ? measure(textRegions(), 'text') : measure([controlRegion, ...labels], 'elements');
    if (!tightFileLabels && capture && !fits(capture)) {
        // A block label can be much wider than its visible text. Keep the
        // control and every associated text fragment inside the same limit.
        capture = measure(textRegions(), 'text');
    }
    const wideGroup = !fits(capture);
    if (wideGroup) {
        // A fully visible group heading can sit across a responsive row from
        // its control. The direct label and control must still fit together.
        if (mode !== 'recorded' || adjacent || tightFileLabels || !captionsAvailable
            || !captions.length || captions.length > 16 || !fits(capture, 1584)
            || !fits(measure(textRegions(directLabels), 'text'), 704)) return null;
    }
    let {left, top, right, bottom} = capture;
    left = Math.max(0, left-8); top = Math.max(0, top-8);
    right = Math.min(innerWidth, right+8); bottom = Math.min(innerHeight, bottom+8);
    // Relative bounds survive the translation into each parent viewport and
    // the screenshot's uniform raster scale. Include them in the repeated
    // geometry observation even if the surrounding label bounds stay fixed.
    const focus = [(control.left-left)/(right-left), (control.top-top)/(bottom-top),
        (control.right-left)/(right-left), (control.bottom-top)/(bottom-top)];
    const relative = box => [(box.left-left)/(right-left), (box.top-top)/(bottom-top),
        (box.right-left)/(right-left), (box.bottom-top)/(bottom-top)];
    const inside = box => box && box.left >= left && box.top >= top && box.right <= right && box.bottom <= bottom;
    const sectionFocus = [], sectionText = [];
    if (captionsAvailable && captions.length <= 16) {
        for (const caption of captions) {
            const box = measure(textRegions(caption, false), 'text');
            if (!inside(box)) {
                sectionFocus.length = 0;
                sectionText.length = 0;
                break;
            }
            sectionFocus.push(relative(box));
            // Only read text from the bounded, painted caption nodes above.
            sectionText.push(caption.map(node => node.textContent).join(' ').trim().replace(/\s+/g, ' '));
        }
    }
    let labelFocus = null;
    if (sectionFocus.length || (mode === 'recorded' && tightFileLabels)) {
        const label = measure(textRegions(directLabels, false), 'text');
        if (inside(label)) labelFocus = relative(label);
    }
    if (wideGroup && (!labelFocus || sectionFocus.length !== captions.length)) return null;
    // DOM ranges in same-origin frames use child viewport coordinates. Bind
    // the rendered crop to each native frame owner before using page pixels.
    let view = this.ownerDocument.defaultView;
    for (let frames = 0; projectInline && view && view !== view.top; frames++) {
        if (frames >= 4) return null;
        const owner = view.frameElement, outer = owner?.ownerDocument.defaultView;
        if (!owner?.isConnected || !outer || outer !== view.parent) return null;
        if (Math.abs(owner.clientWidth - view.innerWidth) > .5 || Math.abs(owner.clientHeight - view.innerHeight) > .5) return null;
        const box = owner.getBoundingClientRect(), style = outer.getComputedStyle(owner);
        if (Math.abs(box.width - owner.offsetWidth) > .5 || Math.abs(box.height - owner.offsetHeight) > .5
            || [style.paddingLeft, style.paddingTop, style.paddingRight, style.paddingBottom].some(value => parseFloat(value) !== 0)) return null;
        let parent = owner;
        for (let depth = 0; parent; parent = parent.parentElement) {
            if (depth++ >= 64) return null;
            const css = outer.getComputedStyle(parent);
            if (css.transform !== 'none' || css.perspective !== 'none' || css.translate !== 'none'
                || css.rotate !== 'none' || css.scale !== 'none' || Number(css.zoom) !== 1
                || css.visibility !== 'visible' || Number(css.opacity) === 0) return null;
        }
        const x = box.left + owner.clientLeft, y = box.top + owner.clientTop;
        left += x; right += x; top += y; bottom += y;
        if (left < 0 || top < 0 || right > outer.innerWidth || bottom > outer.innerHeight) return null;
        const dx = Math.min(.5, (right - left) / 4), dy = Math.min(.5, (bottom - top) / 4);
        if (![left + dx, right - dx].every(px => [top + dy, bottom - dy]
            .every(py => outer.document.elementFromPoint(px, py) === owner))
            || outer.document.elementFromPoint((left + right) / 2, (top + bottom) / 2) !== owner) return null;
        view = outer;
    }
    if (!view) return null;
    return {bounds:[left,top,right,top,right,bottom,left,bottom], viewport:[view.innerWidth,view.innerHeight],
        focus, label_focus:labelFocus, section_focus:sectionFocus, section_text:sectionText,
        adjacent_caption:adjacent?.text ?? null};
}
