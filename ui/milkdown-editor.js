import { mermaidView } from './mermaid-view.js';
import './editor-compat.js';
import { observeComposition } from './editor-composition.js';
import { insertLiteral, pasteClipboard } from './editor-paste.js';
import { Editor, rootCtx, defaultValueCtx, editorViewCtx, editorViewOptionsCtx, parserCtx, serializerCtx } from '@milkdown/core';
import { commonmark, imageSchema, linkSchema } from '@milkdown/preset-commonmark';
import { createTableMenu } from './editor-table-menu.js';
import { createInsertMenu } from './editor-insert-menu.js';
import { addRowWithAlignment, createTable, gfm } from '@milkdown/preset-gfm';
import { selectedRect } from '@milkdown/prose/tables';
import { history } from '@milkdown/plugin-history';
import { $node, $prose } from '@milkdown/utils';
import { AllSelection, Plugin, PluginKey, EditorState, TextSelection } from '@milkdown/prose/state';
import { closeHistory, isHistoryTransaction, undo, redo, undoDepth } from '@milkdown/prose/history';
import { Decoration, DecorationSet } from '@milkdown/prose/view';
import { preservesMarkdown } from './markdown-policy.mjs';
import { createFormatMenu } from './editor-format-menu.js';

// Source attributes remain serializable, but never become requests or navigation.
const inertImage = imageSchema.extendSchema(previous => ctx => ({
  ...previous(ctx), parseDOM: [],
  toDOM: node => {
    const image = document.createElement('span');
    image.setAttribute('data-inert-image', '');
    image.contentEditable = 'false';
    image.setAttribute('role', 'img');
    window.jajanLanguage.bind(image, 'aria-label', '이미지 표시 안 함');
    if (node.attrs.alt) image.textContent = node.attrs.alt;
    else window.jajanLanguage.bind(image, 'textContent', '이미지 표시 안 함');
    return image;
  },
}));
const inertLink = linkSchema.extendSchema(previous => ctx => ({
  ...previous(ctx), parseDOM: [], toDOM: () => ['span', { 'data-inert-link': '' }, 0],
}));

// A distinct node keeps raw Markdown identifiable through undo and redo.
const rawMarkdown = $node('raw_markdown', () => ({
  group: 'block', content: 'text*', marks: '', code: true,
  toDOM: () => ['pre', ['code', 0]],
  parseMarkdown: { match: () => false },
  toMarkdown: { match: node => node.type.name === 'raw_markdown', runner: (state, node) => state.addNode('text', undefined, node.textContent) },
}));

export async function createMemoEditor(root, onChange) {
  let editor, view, baseDoc, baseMarkdown = '', baseRevision = -1;
  let loading = true, locked = false, sourceMode = false, decorations = DecorationSet.empty;
  let composition = false, restoreInputFocus = false, pendingWrite = false;
  let formatMenu, insertMenu, tableMenu, inputSession;
  const restoredFrom = new PluginKey('restoredDraftOrigin');
  const status = () => ({
    dirty: !!baseDoc && !view.state.doc.eq(baseDoc),
    composing: composition || !!view?.composing,
    sourceMode, revision: baseRevision, draftRevision: view && restoredFrom.getState(view.state),
  });
  const changed = () => { if (!loading && view) onChange(status()); };
  function tableView() {
    const dom = document.createElement('div');
    dom.className = 'editor-table-scroll';
    const table = document.createElement('table');
    const contentDOM = table.createTBody();
    dom.append(table);
    return { dom, contentDOM };
  }
  function taskView(node, editorView, getPos) {
    const dom = document.createElement('li');
    const button = document.createElement('button');
    button.type = 'button'; button.className = 'editor-task';
    button.contentEditable = 'false'; button.setAttribute('role', 'checkbox');
    window.jajanLanguage.bind(button, 'aria-label', '완료 상태');
    const contentDOM = document.createElement('div');
    dom.append(button, contentDOM);
    function update(next) {
      if (next.type !== node.type) return false;
      node = next;
      const task = typeof node.attrs.checked === 'boolean';
      button.hidden = !task; dom.classList.toggle('task-item', task);
      dom.dataset.itemType = task ? 'task' : 'list';
      dom.dataset.checked = String(node.attrs.checked);
      button.setAttribute('aria-checked', String(!!node.attrs.checked));
      button.disabled = locked || sourceMode;
      return true;
    }
    update(node);
    button.addEventListener('mousedown', event => event.preventDefault());
    button.addEventListener('click', event => {
      event.preventDefault();
      if (locked || sourceMode || composition || editorView.composing) return;
      const pos = getPos();
      if (typeof pos === 'number') editorView.dispatch(editorView.state.tr.setNodeMarkup(pos, undefined, { ...node.attrs, checked: !node.attrs.checked }));
    });
    return { dom, contentDOM, update, stopEvent: event => button.contains(event.target), ignoreMutation: mutation => mutation.type === 'attributes' && (mutation.target === dom || mutation.target === button) };
  }
  function canEditFocused(target) {
    return !locked && !composition && !target.composing && target.hasFocus();
  }
  function exitFinalBlock(target, event) {
    if (sourceMode) return false;
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowDown') return false;
    if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey || event.isComposing ||
        event.keyCode === 229 || !canEditFocused(target)) return false;

    const { doc, selection, schema } = target.state;
    const cursor = selection.$cursor;
    // At the document's last text position only closing node boundaries remain.
    if (!cursor || cursor.pos + cursor.depth !== doc.content.size) return false;
    let inTableOrCode = false;
    for (let depth = cursor.depth; depth > 0; depth--) {
      const type = cursor.node(depth).type;
      if (type === schema.nodes.table || type === schema.nodes.code_block) {
        inTableOrCode = true;
        break;
      }
    }
    if (!inTableOrCode) return false;

    const end = doc.content.size;
    const tr = closeHistory(target.state.tr).insert(end, schema.nodes.paragraph.create());
    tr.setSelection(TextSelection.create(tr.doc, end + 1));
    event.preventDefault();
    target.dispatch(tr.scrollIntoView());
    return true;
  }
  async function pastePlain(target) {
    if (!canEditFocused(target)) return;
    const { doc, selection } = target.state;
    const text = await window.__TAURI__.clipboardManager.readText();
    if (canEditFocused(target) && target.state.doc === doc && target.state.selection.eq(selection)) insertLiteral(target, text);
  }
  const integration = $prose(() => new Plugin({
    key: restoredFrom,
    state: {
      init: () => null,
      apply(tr, origin, previous) {
        const restored = tr.getMeta(restoredFrom);
        if (restored !== undefined) return restored;
        // Redo still belongs to the discarded draft. Fresh typing after undo
        // starts a new history branch from the current clean document.
        // Matching the base by typing is not enough: undo could still bring
        // back the stale document. Only detach when that history is gone.
        // Non-history and appended plugin changes can preserve the redo branch.
        if (origin !== null && tr.docChanged && previous.doc.eq(baseDoc) &&
            tr.getMeta('addToHistory') !== false && !tr.getMeta('appendedTransaction') &&
            !isHistoryTransaction(tr) && undoDepth(previous) === 0) return null;
        return origin;
      },
    },
    filterTransaction(tr) {
      if (!tr.docChanged || loading) return true;
      if (inputSession?.historyGroup != null && tr.getMeta('composition') == null && !isHistoryTransaction(tr)) {
        tr.setMeta('composition', inputSession.historyGroup);
      }
      return !locked && (isHistoryTransaction(tr) || !sourceMode ||
        (tr.doc.childCount === 1 && tr.doc.firstChild.type === tr.doc.type.schema.nodes.raw_markdown));
    },
    props: {
      decorations: () => decorations,
      handleTextInput: (_view, from, to, text) => insertMenu?.input(from, to, text) ?? false,
      handleDrop(_view, event) { event.preventDefault(); return true; },
      handleDOMEvents: {
        paste(editorView, event) {
          event.preventDefault();
          if (canEditFocused(editorView)) pasteClipboard(editorView, event.clipboardData, text => editor.action(ctx => ctx.get(parserCtx)(text)));
          return true;
        },
        keydown(editorView, event) {
          if (event.metaKey !== event.ctrlKey && !event.altKey && !event.shiftKey &&
              event.key.toLowerCase() === 'a' && !event.isComposing && event.keyCode !== 229 &&
              canEditFocused(editorView)) {
            event.preventDefault();
            const { doc, tr } = editorView.state;
            // Select document boundaries so replacement includes the list nodes.
            const selection = sourceMode
              ? TextSelection.create(doc, 1, doc.content.size - 1)
              : new AllSelection(doc);
            editorView.dispatch(tr.setSelection(selection));
            return true;
          }
          if (sourceMode && event.key === 'Enter' && !event.isComposing && event.keyCode !== 229 && canEditFocused(editorView)) {
            event.preventDefault();
            editorView.dispatch(editorView.state.tr.insertText('\n').scrollIntoView());
            return true;
          }
          if (insertMenu?.keydown(event) || exitFinalBlock(editorView, event)) return true;
          if (!(event.metaKey || event.ctrlKey) || !event.shiftKey || event.altKey || event.key.toLowerCase() !== 'v') return false;
          event.preventDefault();
          pastePlain(editorView);
          return true;
        },
      },
    },
    view: () => ({ update(current, previous) {
      if (!current.state.doc.eq(previous.doc)) {
        sourceMode = current.state.doc.firstChild?.type.name === 'raw_markdown';
        decorations = DecorationSet.empty;
        changed();
      }
      formatMenu?.update();
      insertMenu?.update();
      tableMenu?.update();
    } }),
  }));
  editor = await Editor.make().config(ctx => {
    ctx.set(rootCtx, root); ctx.set(defaultValueCtx, '');
    ctx.update(editorViewOptionsCtx, options => ({
      ...options, editable: () => !locked,
      attributes: () => ({ role: 'textbox', 'aria-label': window.jajanLanguage.t('메모 본문'), 'aria-multiline': 'true', spellcheck: 'false' }),
      nodeViews: { code_block: mermaidView, list_item: taskView, table: tableView },
    }));
  }).use(commonmark).use(gfm).use(inertImage).use(inertLink).use(rawMarkdown).use(history).use(integration).create();
  view = editor.action(ctx => ctx.get(editorViewCtx));
  inputSession = observeComposition(view.dom, active => {
    composition = active;
    if (active) { tableMenu?.hide(); formatMenu?.hide(); insertMenu?.hide(); }
    else { insertMenu?.update(); tableMenu?.update(); }
    changed();
  });
  view.dom.id = 'memo-editor';
  const menuHistory = event => {
    if (!view.hasFocus()) return;
    event.preventDefault();
    if (!locked && !status().composing) {
      (event.type === 'jajan-undo' ? undo : redo)(view.state, view.dispatch);
    }
  };
  window.addEventListener('jajan-undo', menuHistory);
  window.addEventListener('jajan-redo', menuHistory);
  window.addEventListener('jajan-paste-plain', () => pastePlain(view));
  window.jajanLanguage.bind(view.dom, 'aria-label', '메모 본문');
  formatMenu = createFormatMenu(view, root, () => !locked && !sourceMode && !status().composing);
  insertMenu = createInsertMenu(view, root.parentElement, () => !locked && !sourceMode && !status().composing, () => editor.action(ctx => createTable(ctx, 2, 2)));
  tableMenu = createTableMenu(view, root.parentElement, () => !locked && !sourceMode && !status().composing,
    (state, dispatch) => editor.action(ctx => {
      const rect = selectedRect(state);
      dispatch(addRowWithAlignment(ctx, state.tr, rect, rect.bottom));
    }));
  const refreshLanguage = () => { view.setProps({}); tableMenu.update(); };
  window.addEventListener('jajan-language-change', refreshLanguage);
  loading = false;

  function load(note, preserveHistory = false) {
    const scroll = root.parentElement.scrollTop;
    loading = true;
    try {
      let doc;
      try {
        doc = editor.action(ctx => ctx.get(parserCtx)(note.markdown));
        if (!doc) throw new Error('메모 원문을 읽지 못했습니다');
        // Milkdown folds a standalone trailing <br> into an empty paragraph and
        // omits the final typing paragraph when serializing. Keep an explicit
        // saved blank line separate from that typing area on subsequent saves.
        const last = doc.lastChild;
        if (last?.type === doc.type.schema.nodes.paragraph && !last.content.size &&
            /(?:^|\n)[ \t]*<br[ \t]*\/?[ \t]*>[ \t\r\n]*$/i.test(note.markdown)) {
          doc = doc.copy(doc.content.addToEnd(last.type.create()));
        }
        const serialized = editor.action(ctx => ctx.get(serializerCtx)(doc));
        sourceMode = !preservesMarkdown(note.markdown, serialized);
      } catch {
        sourceMode = true;
      }
      if (sourceMode) doc = view.state.schema.node('doc', null, [view.state.schema.node('raw_markdown', null, note.markdown ? view.state.schema.text(note.markdown) : undefined)]);
      const position = value => doc.resolve(Math.min(value, doc.content.size));
      const selection = TextSelection.between(position(view.state.selection.anchor), position(view.state.selection.head));
      if (preserveHistory) {
        if (!view.state.doc.eq(doc)) {
          const tr = closeHistory(view.state.tr).replaceWith(0, view.state.doc.content.size, doc.content);
          tr.setSelection(TextSelection.between(tr.doc.resolve(selection.anchor), tr.doc.resolve(selection.head)));
          view.dispatch(tr.setMeta(restoredFrom, null));
          view.dispatch(closeHistory(view.state.tr));
        }
      } else {
        view.updateState(EditorState.create({ doc, schema: view.state.schema, plugins: view.state.plugins, selection }));
      }
      baseDoc = doc; baseMarkdown = note.markdown; baseRevision = note.revision;
      decorations = DecorationSet.empty;
      view.setProps({ editable: () => !locked });
      view.dom.setAttribute('aria-readonly', String(locked));
      formatMenu.hide();
      insertMenu.hide();
      root.parentElement.scrollTop = scroll;
    } finally { loading = false; }
    insertMenu.update();
    return status();
  }
  const draftSnapshot = () => ({ sourceMode, doc: view.state.doc, revision: restoredFrom.getState(view.state) ?? baseRevision });
  return {
    status,
    sync(note) {
      if (baseRevision === note.revision) return status();
      if (baseRevision >= 0 && baseMarkdown === note.markdown) { baseRevision = note.revision; return status(); }
      if (status().composing || locked) return { ...status(), deferred: true };
      return load(note, baseRevision >= 0);
    },
    discard(note) {
      const draft = draftSnapshot();
      load(note);
      return draft;
    },
    restore(draft) {
      if (locked || pendingWrite || draft.sourceMode !== sourceMode || status().composing || status().dirty) return false;
      if (view.state.doc.eq(draft.doc)) return true;
      const tr = view.state.tr.replaceWith(0, view.state.doc.content.size, draft.doc.content);
      view.dispatch(closeHistory(tr).setMeta(restoredFrom, draft.revision));
      return view.state.doc.eq(draft.doc);
    },
    markdown() {
      if (status().composing) throw new Error('한글 조합을 마친 뒤 저장해 주세요');
      if (sourceMode) return view.state.doc.firstChild.textContent;
      return status().dirty ? editor.action(ctx => ctx.get(serializerCtx)(view.state.doc)) : baseMarkdown;
    },
    capture() { return { ...draftSnapshot(), markdown: this.markdown() }; },
    pending(value) { pendingWrite = value; },
    saved(note, snapshot) {
      if (restoredFrom.getState(view.state) !== null) view.dispatch(view.state.tr.setMeta(restoredFrom, null));
      baseDoc = snapshot?.doc || view.state.doc; baseMarkdown = note.markdown; baseRevision = note.revision;
      decorations = DecorationSet.empty;
      view.setProps({});
      changed();
    },
    lock(value) {
      if (value) restoreInputFocus = view.hasFocus();
      locked = value;
      view.setProps({ editable: () => !locked });
      view.dom.setAttribute('aria-readonly', String(locked));
      root.querySelectorAll('.editor-task').forEach(button => { button.disabled = locked || sourceMode; });
      if (!value && restoreInputFocus && document.activeElement === document.body && document.hasFocus()) view.focus();
      if (!value) restoreInputFocus = false;
      formatMenu.update();
      insertMenu.update();
      tableMenu.update();
    },
    highlight(html) {
      if (status().dirty || status().composing || sourceMode) return;
      // Rust owns the sanitized diff. Map visible text to document positions;
      // deleted text is an inert decoration, never part of the editable document.
      const source = document.createElement('div'); source.innerHTML = html;
      const positions = [], chars = [];
      view.state.doc.descendants((node, pos) => {
        if (node.isText) for (let i = 0; i < node.text.length; i++) { chars.push(node.text[i]); positions.push(pos + i); }
      });
      const text = chars.join('');
      let cursor = 0;
      const marks = [];
      const taskPositions = [];
      view.state.doc.descendants((node, pos) => { if (node.type.name === 'list_item' && typeof node.attrs.checked === 'boolean') taskPositions.push({ node, pos }); });
      let taskIndex = 0;
      function visit(node, kind = '') {
        if (node.nodeType === 1 && node.classList.contains('change-removed')) {
          const anchor = positions[Math.min(cursor, positions.length - 1)] || 1;
          const value = node.textContent;
          marks.push(Decoration.widget(anchor, () => {
            const span = document.createElement('span'); span.className = 'change-removed'; span.contentEditable = 'false'; span.textContent = value; return span;
          }, { side: -1, ignoreSelection: true }));
          return;
        }
        if (node.nodeType === 1) {
          if (node.tagName === 'MARK') kind = node.className;
          if (node.classList.contains('task-checkbox')) {
            const task = taskPositions[taskIndex++];
            if (task && kind) marks.push(Decoration.node(task.pos, task.pos + task.node.nodeSize, { class: kind }));
            return;
          }
          for (const child of node.childNodes) visit(child, kind);
        } else if (node.nodeType === 3) {
          const value = node.textContent;
          if (!value.trim()) return;
          const start = text.indexOf(value, cursor);
          if (start >= 0) {
            if (kind) marks.push(Decoration.inline(positions[start], positions[start + value.length - 1] + 1, { class: kind }));
            cursor = start + value.length;
          }
        }
      }
      visit(source);
      decorations = DecorationSet.create(view.state.doc, marks);
      view.setProps({});
    },
    focus: () => view.focus(),
    destroy: () => {
      inputSession.destroy();
      window.removeEventListener('jajan-undo', menuHistory); window.removeEventListener('jajan-redo', menuHistory); window.removeEventListener('jajan-language-change', refreshLanguage); formatMenu.destroy(); insertMenu.destroy(); tableMenu.destroy(); return editor.destroy(); },
  };
}
