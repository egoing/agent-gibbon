import { sanitizeLinkHref } from '@milkdown/preset-commonmark';
import { closeHistory } from '@milkdown/prose/history';
import { toggleMark, setBlockType } from '@milkdown/prose/commands';

// This toolbar edits the existing ProseMirror selection; it never owns a draft.
export function createFormatMenu(view, root, enabled) {
  let dismissedSelection;
  const menu = document.createElement('div');
  menu.id = 'selection-format'; menu.className = 'selection-format'; menu.hidden = true;
  menu.setAttribute('role', 'toolbar'); window.jajanLanguage.bind(menu, 'aria-label', '선택한 글자 서식');
  const actions = [
    ['굵게', 'B', 'strong'], ['기울임', 'I', 'emphasis'], ['취소선', 'S', 'strike_through'],
    ['코드', '코드', 'inlineCode'], ['큰제목', '큰제목', 1], ['작은제목', '작은제목', 2], ['본문', 'P', 0], ['링크 추가', '링크 추가', 'link'],
  ];
  const buttons = actions.map(([label, text, type]) => {
    const button = document.createElement('button');
    button.type = 'button'; window.jajanLanguage.bind(button, 'textContent', text); window.jajanLanguage.bind(button, 'title', label);
    window.jajanLanguage.bind(button, 'aria-label', label); button.dataset.format = String(type);
    button.addEventListener('mousedown', event => event.preventDefault());
    button.addEventListener('click', () => {
      if (!enabled()) return;
      if (type === 'link') { openLink(); return; }
      const command = typeof type === 'number'
        ? setBlockType(type ? view.state.schema.nodes.heading : view.state.schema.nodes.paragraph, type ? { level: type } : undefined)
        : toggleMark(view.state.schema.marks[type]);
      command(view.state, view.dispatch, view);
      view.focus(); update();
    });
    menu.appendChild(button); return button;
  });
  const form = document.createElement('form');
  form.className = 'selection-link-form';
  form.hidden = true;
  const address = document.createElement('input');
  address.type = 'text'; address.inputMode = 'url'; address.required = true;
  address.autocomplete = 'off'; address.spellcheck = false;
  for (const field of ['placeholder', 'aria-label']) window.jajanLanguage.bind(address, field, '링크 주소');
  const apply = document.createElement('button'), cancel = document.createElement('button');
  apply.type = 'submit'; cancel.type = 'button';
  window.jajanLanguage.bind(apply, 'textContent', '적용');
  window.jajanLanguage.bind(cancel, 'textContent', '취소');
  form.append(address, apply, cancel);
  menu.append(form);
  let target;
  function closeLink() {
    target = null;
    form.hidden = true;
    buttons.forEach(button => { button.hidden = false; });
  }
  function openLink() {
    const { selection, doc, schema } = view.state;
    target = { selection, doc };
    const existing = schema.marks.link.isInSet(selection.$from.nodeAfter?.marks || []);
    address.setCustomValidity('');
    address.value = existing?.attrs.href || '';
    buttons.forEach(button => { button.hidden = true; });
    form.hidden = false;
    address.focus(); address.select(); update();
  }
  function cancelLink() { closeLink(); view.focus(); update(); }
  cancel.addEventListener('click', cancelLink);
  address.addEventListener('input', () => address.setCustomValidity(''));
  form.addEventListener('keydown', event => {
    event.stopPropagation();
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Escape') { event.preventDefault(); cancelLink(); }
  });
  form.addEventListener('submit', event => {
    event.preventDefault();
    if (!target || !enabled() || target.doc !== view.state.doc || !target.selection.eq(view.state.selection)) return hide();
    const href = sanitizeLinkHref(address.value);
    if (!href) {
      address.setCustomValidity(window.jajanLanguage.t('링크 주소를 확인해 주세요'));
      address.reportValidity();
      return;
    }
    const { from, to } = target.selection;
    const mark = view.state.schema.marks.link.create({ href });
    closeLink();
    view.dispatch(closeHistory(view.state.tr).addMark(from, to, mark));
    view.focus(); update();
  });
  document.body.appendChild(menu);
  const viewport = root.parentElement;
  function update() {
    const { selection, doc, schema } = view.state;
    if (target && (target.doc !== doc || !target.selection.eq(selection))) closeLink();
    if (!enabled() || !document.hasFocus() || selection.empty || dismissedSelection?.eq(selection) || !view.hasFocus() && !menu.contains(document.activeElement) || !view.dom.getClientRects().length || !doc.textBetween(selection.from, selection.to).trim()) {
      hide(); return;
    }
    const bounds = viewport.getBoundingClientRect();
    const first = view.coordsAtPos(selection.from), last = view.coordsAtPos(selection.to);
    if (bounds.height < 26 || last.bottom < bounds.top || first.top > bounds.bottom) { hide(); return; }
    menu.style.maxWidth = `${Math.max(0, bounds.width - 8)}px`;
    menu.hidden = false;
    buttons.forEach((button, index) => {
      const type = actions[index][2];
      const command = typeof type === 'number' ? setBlockType(type ? schema.nodes.heading : schema.nodes.paragraph, type ? { level: type } : undefined) : toggleMark(schema.marks[type]);
      button.disabled = !command(view.state);
      const active = typeof type === 'number'
        ? selection.$from.parent.type === (type ? schema.nodes.heading : schema.nodes.paragraph) && (!type || selection.$from.parent.attrs.level === type)
        : doc.rangeHasMark(selection.from, selection.to, schema.marks[type]);
      button.setAttribute('aria-pressed', String(active));
    });
    const rect = menu.getBoundingClientRect();
    const left = Math.max(bounds.left + 4, Math.min((first.left + last.left - rect.width) / 2, bounds.right - rect.width - 4));
    const preferredTop = first.top - rect.height - 4 >= bounds.top ? first.top - rect.height - 4 : last.bottom + 4;
    menu.style.left = `${left}px`;
    menu.style.top = `${Math.max(bounds.top, Math.min(preferredTop, bounds.bottom - rect.height))}px`;
  }
  function hide() { closeLink(); menu.hidden = true; }
  menu.addEventListener('keydown', event => {
    if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); dismissedSelection = view.state.selection; hide(); view.focus(); return; }
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
    event.preventDefault();
    const available = buttons.filter(button => !button.disabled);
    const current = available.indexOf(document.activeElement);
    const index = event.key === 'Home' ? 0 : event.key === 'End' ? available.length - 1 : (current + (event.key === 'ArrowRight' ? 1 : -1) + available.length) % available.length;
    available[index]?.focus(); available[index]?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  });
  function keyboard(event) {
    if (event.altKey && event.key === 'F10' && !menu.hidden) { event.preventDefault(); buttons.find(button => !button.disabled)?.focus(); }
  }
  view.dom.addEventListener('keydown', keyboard);
  document.addEventListener('selectionchange', update);
  document.addEventListener('focusin', update);
  viewport.addEventListener('scroll', update, { passive: true, capture: true });
  window.addEventListener('resize', update); window.addEventListener('blur', hide);
  const observer = new MutationObserver(update);
  observer.observe(document.body, { attributes: true, attributeFilter: ['class'] });
  return { update, hide, destroy() {
    menu.remove(); observer.disconnect(); view.dom.removeEventListener('keydown', keyboard);
    document.removeEventListener('selectionchange', update); document.removeEventListener('focusin', update);
    viewport.removeEventListener('scroll', update, true); window.removeEventListener('resize', update); window.removeEventListener('blur', hide);
  } };
}
