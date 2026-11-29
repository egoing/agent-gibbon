import { TextSelection } from '@milkdown/prose/state';
import { closeHistory } from '@milkdown/prose/history';

function insertionChoices(state) {
  const { empty, $from } = state.selection;
  if (!empty || $from.parent.type.name !== 'paragraph' || $from.parent.content.size) return [];
  const parent = $from.node(-1), index = $from.index(-1);
  return ['heading', 'bullet_list', 'code_block', 'table'].filter(type =>
    parent.canReplaceWith(index, index + 1, state.schema.nodes[type]));
}

export function createInsertMenu(view, viewport, enabled, makeTable) {
  const menu = document.createElement('div');
  menu.className = 'selection-format insert-menu';
  menu.hidden = true;
  menu.setAttribute('role', 'listbox');
  window.jajanLanguage.bind(menu, 'aria-label', '요소 추가');
  const choices = [
    ['제목', 'heading'], ['글머리 목록', 'bullet_list'], ['코드 블록', 'code_block'], ['표', 'table'],
  ];
  // Keep the placeholder outside contenteditable so the empty paragraph keeps its native caret.
  const hint = document.createElement('span');
  hint.className = 'slash-hint';
  hint.hidden = true;
  hint.setAttribute('aria-hidden', 'true');
  window.jajanLanguage.bind(hint, 'textContent', '/를 눌러보세요');
  viewport.append(hint);
  function updateHint() {
    const { state } = view;
    const { $from } = state.selection;
    hint.hidden = true;
    if (!enabled() || !insertionChoices(state).length ||
        (!view.hasFocus() && !(state.doc.childCount === 1 && $from.depth === 1))) return;
    const line = view.nodeDOM($from.before())?.getBoundingClientRect();
    const bounds = viewport.getBoundingClientRect();
    if (!line || line.top < bounds.top || line.bottom > bounds.bottom) return;
    const right = Math.min(line.right, bounds.right);
    const left = Math.max(line.left, bounds.left);
    if (right <= left) return;
    hint.style.left = left + 'px';
    hint.style.top = line.top + 'px';
    hint.style.width = (right - left) + 'px';
    hint.hidden = false;
  }
  let anchor = null, active = 0;
  function hide() {
    anchor = null;
    hint.hidden = true;
    menu.hidden = true;
    view.dom.removeAttribute('aria-activedescendant');
    view.dom.removeAttribute('aria-controls');
  }
  function valid() {
    const { empty, $from } = view.state.selection;
    return enabled() && view.hasFocus() && empty && $from.pos === anchor &&
      $from.parent.type.name === 'paragraph' && $from.parent.textContent === '/';
  }
  function choose(index) {
    if (!valid() || buttons[index].disabled) return hide();
    const { state } = view;
    const { $from } = state.selection;
    const type = choices[index][1];
    const block = type === 'table' ? makeTable() : state.schema.nodes[type].createAndFill();
    const start = $from.before();
    const tr = closeHistory(state.tr).replaceWith(start, $from.after(), block);
    tr.setSelection(TextSelection.near(tr.doc.resolve(start + 1)));
    hide();
    view.dispatch(tr.scrollIntoView());
  }
  const buttons = choices.map(([label], i) => {
    const button = document.createElement('button');
    button.id = view.dom.id + '-insert-' + i;
    button.tabIndex = -1;
    button.type = 'button';
    button.setAttribute('role', 'option');
    window.jajanLanguage.bind(button, 'textContent', label);
    button.addEventListener('mousedown', e => e.preventDefault());
    button.addEventListener('click', () => choose(i));
    menu.append(button);
    return button;
  });
  menu.id = view.dom.id + '-insert-menu';
  document.body.append(menu);
  function select(index) {
    active = index;
    buttons.forEach((b, i) => b.setAttribute('aria-selected', String(i === active)));
    view.dom.setAttribute('aria-activedescendant', buttons[index].id);
    buttons[index].scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
  function update() {
    updateHint();
    if (anchor === null) return;
    if (!valid()) return hide();
    const box = viewport.getBoundingClientRect(), caret = view.coordsAtPos(anchor);
    if (caret.bottom < box.top || caret.top > box.bottom) return hide();
    menu.style.maxWidth = Math.max(0, box.width - 8) + 'px';
    const rect = menu.getBoundingClientRect();
    menu.style.left = Math.max(box.left, Math.min(caret.left, box.right - rect.width)) + 'px';
    menu.style.top = Math.max(box.top, caret.bottom + rect.height <= box.bottom ? caret.bottom : caret.top - rect.height) + 'px';
  }
  function input(from, to, text) {
    const { $from } = view.state.selection;
    if (text !== '/' || !enabled() || from !== to || from !== $from.pos) return false;
    const available = insertionChoices(view.state);
    buttons.forEach((b, i) => { b.disabled = !available.includes(choices[i][1]); });
    const first = buttons.findIndex(b => !b.disabled);
    if (first < 0) return false;
    view.dispatch(view.state.tr.insertText('/', from, to));
    anchor = from + 1;
    menu.hidden = false;
    view.dom.setAttribute('aria-controls', menu.id);
    select(first);
    update();
    return true;
  }
  function keydown(event) {
    if (menu.hidden || !valid() || event.isComposing) return false;
    const next = ['ArrowDown', 'ArrowRight'].includes(event.key);
    if (next || ['ArrowUp', 'ArrowLeft'].includes(event.key)) {
      let i = active;
      do { i = (i + (next ? 1 : -1) + buttons.length) % buttons.length; } while (buttons[i].disabled);
      select(i);
    } else if (event.key === 'Enter') choose(active);
    else if (event.key === 'Escape') hide();
    else return false;
    event.preventDefault();
    event.stopPropagation();
    return true;
  }
  view.dom.addEventListener('focus', update);
  view.dom.addEventListener('blur', hide);
  const observer = new ResizeObserver(update);
  observer.observe(view.dom);
  observer.observe(viewport);
  window.addEventListener('blur', hide);
  window.addEventListener('resize', update);
  viewport.addEventListener('scroll', update);
  return { input, keydown, update, hide, destroy() {
    hide();
    observer.disconnect();
    hint.remove();
    menu.remove();
    view.dom.removeEventListener('focus', update);
    view.dom.removeEventListener('blur', hide);
    window.removeEventListener('blur', hide);
    window.removeEventListener('resize', update);
    viewport.removeEventListener('scroll', update);
  } };
}
