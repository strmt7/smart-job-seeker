(rowIndex => {
  const rows = [];
  const selection = Array.isArray(rowIndex) ? new Set(rowIndex) : null;
  let selected = selection ? Object.create(null) : null;
  const result = { rows, incomplete: false, heading_extent: null,
    viewport: [scrollX, scrollY, innerWidth, innerHeight, devicePixelRatio] };
  const headings = 'legend, h2, h3, h4, h5, h6, [role="heading"]';
  const groups = 'section, article, fieldset, [role="region"], [role="group"], [role="article"]';
  const term = 'dt, [role="term"]';
  const definition = 'dd, [role="definition"]';
  const tableSelector = 'table, [role="table"]';
  const rowHeader = 'th:not([scope="col" i], [scope="colgroup" i]), [role="rowheader"]';
  const columnHeader = 'th[scope="col" i], th[scope="colgroup" i], [role="columnheader"]';
  const cell = 'td, [role="cell"]';
  const maxElements = 20_000;
  const visible = node => node.checkVisibility({
    opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true,
  }) && !node.closest('[aria-hidden="true" i], [inert]');
  const renderedLabel = node => node.innerText.trim().replace(/\s+/gu, ' ');
  const encoder = new TextEncoder();
  let bytes = 0;
  let ids;

  function references(raw) {
    const tokens = raw && raw.length <= 1000 ? raw.match(/[^\t\n\f\r ]+/gu) : null;
    if (!tokens || tokens.length !== new Set(tokens).size) return null;
    if (ids === undefined) {
      ids = new Map();
      const root = document.documentElement;
      const tree = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
      let scanned = 0;
      for (let node = root; node; node = tree.nextNode()) {
        if (++scanned > maxElements) {
          ids = null;
          break;
        }
        if (node.id) ids.set(node.id, ids.has(node.id) ? null : node);
      }
    }
    const nodes = tokens.map(id => ids?.get(id));
    return nodes.every(Boolean) ? nodes : null;
  }

  function textBounds(node) {
    const range = document.createRange();
    range.selectNodeContents(node);
    const rect = range.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const inViewport = rect.left >= 0 && rect.top >= 0
      && rect.right <= innerWidth && rect.bottom <= innerHeight;
    const visible = inViewport && Array.from(range.getClientRects()).every(part => {
      if (part.width <= 0 || part.height <= 0) return true;
      const target = document.elementFromPoint(part.x + part.width / 2, part.y + part.height / 2);
      return target === node || node.contains(target);
    });
    // Page clips cannot reveal a section hidden inside a different scrollport
    // or reliably place a viewport-anchored element at document coordinates.
    let pageClip = !inViewport || visible;
    for (let owner = node; pageClip && owner; owner = owner.parentElement) {
      const style = getComputedStyle(owner);
      if (['fixed', 'sticky'].includes(style.position) || style.clipPath !== 'none'
          || style.maskImage !== 'none' || style.contain.split(' ').some(value =>
            ['paint', 'strict', 'content'].includes(value))) {
        pageClip = false;
      } else if (owner !== document.body && owner !== document.documentElement
          && (style.overflowX !== 'visible' || style.overflowY !== 'visible')) {
        const box = owner.getBoundingClientRect();
        const left = box.left + owner.clientLeft;
        const top = box.top + owner.clientTop;
        pageClip = style.transform === 'none'
          && (style.overflowX === 'visible' || (rect.left >= left && rect.right <= left + owner.clientWidth))
          && (style.overflowY === 'visible' || (rect.top >= top && rect.bottom <= top + owner.clientHeight));
      }
    }
    return { document: [rect.x + scrollX, rect.y + scrollY, rect.width, rect.height],
      in_image: visible, page_clip: pageClip };
  }

  function groupHeadings(label) {
    const sectionNodes = [];
    for (let parent = label.parentElement; parent; parent = parent.parentElement) {
      if (!parent.matches(groups)) continue;
      const reference = parent.getAttribute('aria-labelledby');
      const titles = reference
        ? references(reference)
        : Array.from(parent.children).filter(node => node.matches(headings) && visible(node));
      if (!titles || titles.length > 1 || titles.some(node => !parent.contains(node) || !visible(node))) {
        return null;
      }
      if (titles.length === 1) sectionNodes.push(titles[0]);
    }
    sectionNodes.reverse();
    // An adjacent subheading can identify a list in a flat review layout.
    // Require rendered order and retain explicit ancestor headings only once.
    const list = label.matches(term) ? label.closest('dl, [role="list"]') : null;
    const heading = list?.previousElementSibling;
    if (heading?.matches(headings) && !heading.matches('legend, [aria-level="1"]')
        && visible(heading) && !sectionNodes.includes(heading)) {
      const title = heading.getBoundingClientRect();
      const body = list.getBoundingClientRect();
      if (title.width > 0 && title.height > 0 && title.bottom <= body.top
          && title.left < body.right && title.right > body.left) sectionNodes.push(heading);
    }
    return sectionNodes;
  }

  function outputLabel(value) {
    const native = value.labels;
    if (native.length > 1) return null;
    if (native[0]?.hasAttribute('for') && references(value.id)?.[0] !== value) return null;
    const explicit = value.getAttribute('aria-labelledby');
    const linked = explicit === null ? Array.from(native) : references(explicit);
    if (linked?.length !== 1) return null;
    const [label] = linked;
    if (!(label instanceof HTMLElement) || (native.length && label !== native[0])
        || (label instanceof HTMLLabelElement && label.control && label.control !== value)
        || label.contains(value) || value.contains(label) || !visible(label)
        || label.closest(groups) !== value.closest(groups)) return null;
    return label;
  }

  function tableValue(table, label, cells) {
    // A single adjacent cell is unambiguous in a conventional row. Additional
    // cells need explicit headers so action columns cannot be read as answers.
    if (cells.length === 1 && !cells[0].hasAttribute('headers')) {
      return label.nextElementSibling === cells[0] ? cells[0] : null;
    }
    let answer = null;
    for (const value of cells) {
      const headers = references(value.getAttribute('headers'));
      if (!headers || headers.some(header =>
        header.closest(tableSelector) !== table
        || !(header === label || header.matches(columnHeader)))) return null;
      if (headers.includes(label)) {
        if (answer) return null;
        answer = value;
      }
    }
    return answer;
  }

  function record(label, value) {
    const sectionNodes = label && groupHeadings(label);
    if (!sectionNodes || !value || !visible(value)) {
      result.incomplete = true;
      return;
    }
    const key = { sections: sectionNodes.map(renderedLabel), label: renderedLabel(label) };
    const displayed = value.innerText;
    if (![...key.sections, key.label].every(text => text && encoder.encode(text).length <= 1000)
        || encoder.encode(displayed).length > 1000) {
      result.incomplete = true;
      return;
    }
    const nodes = [...sectionNodes, label, value];
    const rects = nodes.map(textBounds);
    const entry = { answer: { key, value: displayed },
      bounds: rects.some(rect => rect === null) ? null : rects };
    bytes += encoder.encode(JSON.stringify(entry)).length;
    if (bytes > 96 * 1024) {
      result.incomplete = true;
      return;
    }
    if (rows.length === rowIndex) selected = nodes;
    if (selection?.has(rows.length)) selected[rows.length] = nodes;
    rows.push(entry);
  }

  const tree = document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT);
  let scanned = 0;
  for (let node = tree.nextNode(); node; node = tree.nextNode()) {
    if (++scanned > maxElements || bytes > 96 * 1024) {
      result.incomplete = true;
      break;
    }
    if (node.matches(`h1, ${headings}`) && visible(node)) {
      const heading = textBounds(node);
      if (heading?.in_image) {
        const [x, y, width, height] = heading.document;
        const [left, top, right, bottom] = result.heading_extent ?? [x, y, x + width, y + height];
        result.heading_extent = [Math.min(left, x), Math.min(top, y),
          Math.max(right, x + width), Math.max(bottom, y + height)];
      }
    }
    if (node.matches(term) && node.closest('dl, [role="list"], [role="group"]') && visible(node)) {
      const value = node.nextElementSibling;
      const singlePair = value?.matches(definition)
        && !node.previousElementSibling?.matches(term)
        && !value.nextElementSibling?.matches(definition);
      record(node, singlePair ? value : null);
    } else if (node instanceof HTMLOutputElement
        && (node.labels.length || node.hasAttribute('aria-labelledby'))
        && !node.closest(`${definition}, ${cell}`) && visible(node)) {
      record(outputLabel(node), node);
    } else if (node.matches('tr, [role="row"]') && node.closest(tableSelector) && visible(node)) {
      const cells = Array.from(node.children).filter(child => child.matches(cell) && visible(child));
      if (!cells.length) continue;
      const labels = Array.from(node.children).filter(child => child.matches(rowHeader) && visible(child));
      if (labels.length === 1) {
        record(labels[0], tableValue(node.closest(tableSelector), labels[0], cells));
      } else {
        result.incomplete = true;
      }
    }
  }
  return rowIndex === null ? result : { result, selected };
})
