// One edit session owns one memo ID from creation through its last pending save.
function managerEditor(id, target, tools, invoke) {
  tools.classList.add('manager-edit-actions');
  const root = document.createElement('div');
  root.className = 'manager-editor';
  root.hidden = true;
  const section = document.createElement('div');
  section.append(root);
  target.append(section);
  const saveButton = document.createElement('button');
  const cancelButton = document.createElement('button');
  const message = document.createElement('span');
  message.setAttribute('role', 'status');
  const label = window.jajanLanguage.bind;
  label(saveButton, 'textContent', '저장');
  label(cancelButton, 'textContent', '변경 취소');
  tools.append(saveButton, cancelButton, message);

  let editor, loading = false, disposed = false, problem = '';
  let initialized = false;
  function state() { return editor?.status() || {}; }
  function paint() {
    const s = state();
    saveButton.disabled = !s.dirty || s.composing || saves.saving || loading;
    cancelButton.hidden = !s.dirty || !problem;
    cancelButton.disabled = saves.saving || loading || s.composing;
    const status = problem || (saves.saving ? '저장 중' : s.sourceMode ? createEditorSaveSession.sourceModeMessage : '');
    label(message, 'textContent', status);
  }
  const saves = createEditorSaveSession({
    id, getEditor: () => editor,
    run: work => work({invoke}),
    blocked: (automatic = true) => disposed || loading || (automatic && (!initialized || !!problem)),
    onSaved() { problem = ''; },
    onError(error) { problem = String(error); paint(); },
    onState: paint,
  });
  function changed() { paint(); saves.schedule(); }
  async function read(revision, discard = false) {
    if (disposed || loading || saves.saving || (initialized && !discard && state().revision >= Number(revision))) return;
    loading = true;
    if (discard) editor.lock(true);
    try {
      const note = await invoke('manager_text', {id});
      if (disposed) return;
      if (!editor) {
        const {createMemoEditor} = await import('./generated/milkdown.js');
        if (disposed) return;
        editor = await createMemoEditor(root, changed);
        if (disposed) { editor.destroy(); return; }
      }
      if (saves.saving || state().revision > note.revision) return;
      if (discard) editor.discard(note);
      else if (editor.sync(note).conflict) {
        problem = createEditorSaveSession.conflictMessage;
        saves.pause();
        return;
      }
      saves.resume();
      initialized = true;
      root.hidden = false;
      problem = '';
    } catch (error) { if (!disposed) problem = String(error); }
    finally {
      loading = false;
      if (!disposed) { if (discard) editor.lock(false); changed(); }
    }
  }
  saveButton.onclick = saves.flush;
  cancelButton.onclick = () => read(null, true);
  root.onkeydown = event => saves.handleSaveShortcut(event);
  paint();
  return {
    read, flush: saves.flush,
    busy: () => saves.saving || !!state().dirty || !!state().composing,
    activity: () => ({editing: !!state().dirty || !!state().composing, saving: saves.saving}),
    dispose() { disposed = true; saves.dispose(); editor?.destroy(); },
  };
}
