import { addColumnAfter, deleteColumn, deleteRow, isInTable, selectedRect } from '@milkdown/prose/tables';
import { closeHistory } from '@milkdown/prose/history';

export function createTableMenu(view, viewport, enabled, addRow) {
  const bar = document.createElement('div');
  bar.className = 'selection-format table-edit';
  const actions = document.createElement('div');
  actions.hidden = true;
  actions.id = view.dom.id + '-cell-actions';
  const trigger = button('표 편집');
  trigger.setAttribute('aria-controls', actions.id);
  bar.append(trigger, actions);
  document.body.append(bar);
  function button(label) {
    const el = document.createElement('button');
    el.type = 'button';
    window.jajanLanguage.bind(el, 'textContent', label);
    el.addEventListener('mousedown', e => e.preventDefault());
    return el;
  }
  function current() {
    const state = view.state;
    if (!enabled() || !document.hasFocus() || !(view.hasFocus() || bar.contains(document.activeElement)) ||
        !state.selection.empty || !isInTable(state)) return null;
    return selectedRect(state);
  }
  function removeRow(state, dispatch) {
    const rect = selectedRect(state);
    if (rect.top > 0) return deleteRow(state, dispatch);
    // GFM always needs a header. Promote the next row without losing its cells.
    const next = rect.table.child(1);
    const schema = state.schema.nodes;
    const cells = [];
    next.forEach(cell => cells.push(schema.table_header.create(cell.attrs, cell.content)));
    const end = rect.tableStart + rect.table.firstChild.nodeSize + next.nodeSize;
    dispatch(state.tr.replaceWith(rect.tableStart, end, schema.table_header_row.create(null, cells)));
  }
  const options = [
    ['아래에 행 추가', addRow],
    ['오른쪽에 열 추가', addColumnAfter],
    ['현재 행 삭제', removeRow, rect => rect.map.height > 2],
    ['현재 열 삭제', deleteColumn, rect => rect.map.width > 1],
  ];
  const buttons = options.map(([label, command, allowed]) => {
    const el = button(label);
    actions.append(el);
    el.addEventListener('click', () => {
      const rect = current();
      if (!rect || (allowed && !allowed(rect))) return;
      view.focus();
      expand(false);
      command(view.state, tr => view.dispatch(closeHistory(tr).scrollIntoView()));
    });
    return el;
  });
  function expand(open) {
    actions.hidden = !open;
    trigger.setAttribute('aria-expanded', String(open));
  }
  function hide() { expand(false); bar.hidden = true; }
  function update() {
    const rect = current();
    if (!rect) return hide();
    const dom = view.nodeDOM(rect.tableStart - 1);
    const table = dom?.matches('table') ? dom : dom?.querySelector('table');
    if (!table) return hide();
    const box = table.getBoundingClientRect(), bounds = viewport.getBoundingClientRect();
    if (box.bottom <= bounds.top || box.top >= bounds.bottom || box.right <= bounds.left || box.left >= bounds.right) return hide();
    buttons.forEach((el, i) => { el.disabled = options[i][2] ? !options[i][2](rect) : false; });
    bar.hidden = false;
    bar.style.maxWidth = bounds.width + 'px';
    bar.style.maxHeight = bounds.height + 'px';
    const visibleRight = Math.min(box.right, dom.getBoundingClientRect().right);
    const width = bar.offsetWidth, height = bar.offsetHeight;
    const gap = 2;
    const above = box.top - height - gap >= bounds.top;
    const right = !above && visibleRight + gap + width <= bounds.right;
    bar.style.left = Math.max(bounds.left, Math.min(bounds.right - width, right ? visibleRight + gap : visibleRight - width)) + 'px';
    bar.style.top = Math.max(bounds.top, Math.min(bounds.bottom - height, above ? box.top - height - gap : box.top)) + 'px';
  }
  trigger.addEventListener('click', () => { expand(actions.hidden); update(); });
  function keydown(event) {
    if (bar.hidden) return;
    if (event.altKey && event.key === 'F10') {
      event.preventDefault(); trigger.focus();
    } else if (!actions.hidden && event.key === 'Escape') {
      event.preventDefault(); event.stopPropagation(); expand(false); view.focus(); update();
    }
  }
  const listeners = [
    [document, 'focusin', update], [document, 'keydown', keydown, true],
    [window, 'blur', hide], [window, 'resize', update], [viewport, 'scroll', update, true],
  ];
  for (const [target, event, handler, capture] of listeners) target.addEventListener(event, handler, capture);
  hide();
  return { update, hide, destroy() {
    for (const [target, event, handler, capture] of listeners) target.removeEventListener(event, handler, capture);
    bar.remove();
  } };
}
