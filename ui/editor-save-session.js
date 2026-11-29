// Each editor owns its timer, pending write and revision-conflict state.
function createEditorSaveSession({ getEditor, id, run, blocked, onSaved, onError, onState }) {
  let timer, pending, paused = false, disposed = false;
  const cancelTimer = () => clearTimeout(timer);
  function schedule() {
    cancelTimer();
    const state = getEditor()?.status();
    if (disposed || pending || paused || !state?.dirty || state.composing || blocked()) return;
    timer = setTimeout(function autosaveTick() { return save(true); }, 600);
  }
  function save(automatic = false) {
    cancelTimer();
    if (pending) return pending;
    const editor = getEditor(), state = editor?.status();
    if (disposed || state?.composing) return Promise.resolve(false);
    if (!state?.dirty) return Promise.resolve(true);
    if (blocked(automatic) || (automatic && paused)) return Promise.resolve(false);
    let snapshot;
    try { snapshot = editor.capture(); }
    catch (error) { paused = true; onError(error); return Promise.resolve(false); }

    editor.pending(true);
    pending = Promise.resolve().then(() => run(async flow => {
      const args = { markdown: snapshot.markdown, expectedRevision: snapshot.revision };
      if (id !== undefined) args.id = id;
      const note = await flow.invoke('save_note', args);
      paused = false;
      editor.saved(note, snapshot);
      await onSaved(note, flow);
      return true;
    })).catch(error => {
      paused = true;
      onError(error);
      return false;
    }).finally(() => {
      pending = null;
      editor.pending(false);
      if (!disposed) { onState(); schedule(); }
    });
    onState();
    return pending;
  }
  async function flush() {
    do {
      if (!await save()) return false;
    } while (getEditor()?.status().dirty);
    return true;
  }
  return {
    save, flush, schedule, cancelTimer,
    handleSaveShortcut(event, action = flush) {
      if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== 's') return;
      if (event.isComposing || event.keyCode === 229 || getEditor()?.status().composing) return;
      event.preventDefault();
      if (!event.repeat && !event.altKey && !event.shiftKey) action();
    },
    get saving() { return !!pending; },
    get paused() { return paused; },
    pause() { paused = true; cancelTimer(); },
    resume() { paused = false; },
    dispose() { disposed = true; cancelTimer(); },
  };
}
createEditorSaveSession.conflictMessage = '메모가 외부에서 갱신되었습니다. 초안을 복사한 뒤 취소하면 최신 내용을 확인할 수 있습니다.';
createEditorSaveSession.sourceModeMessage = 'Markdown 원문 편집 모드입니다. 원문을 직접 수정할 수 있습니다.';
