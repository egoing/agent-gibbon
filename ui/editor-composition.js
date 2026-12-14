// macOS WebKit can replace Korean syllables through ordinary text input events
// without compositionstart/end, as it also does in the terminal textarea.
export function observeComposition(dom, changed) {
  const webkit = /AppleWebKit/.test(navigator.userAgent) && !/Chrome|Chromium/.test(navigator.userAgent);
  const hangul = /[\u1100-\u11ff\u3130-\u318f\ua960-\ua97f\uac00-\ud7ff]$/u;
  let active = false, fallback = false, group = 0, timer;
  function begin(native) {
    if (active && !fallback && !native) return;
    clearTimeout(timer);
    if (!active) {
      active = true;
      fallback = !native;
      if (fallback) group--;
      changed(true);
    } else if (native) {
      fallback = false;
    }
  }
  function end() {
    if (!active) return;
    clearTimeout(timer);
    // Let the final WebKit mutation reach ProseMirror before replacing the doc.
    timer = setTimeout(() => {
      active = false;
      fallback = false;
      changed(false);
    }, 50);
  }
  function input(event) {
    if (event.isComposing || event.inputType === 'insertCompositionText') begin(true);
    else if (event.inputType === 'insertFromComposition') end();
    else if (webkit && event.isTrusted && ['insertText', 'insertReplacementText'].includes(event.inputType)) {
      if (hangul.test(event.data || '')) begin(false);
      else if (fallback) end();
    }
  }
  function key(event) {
    if (fallback && (event.metaKey || event.ctrlKey ||
      [' ', 'Enter', 'Escape', 'Tab', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'HangulMode'].includes(event.key))) end();
  }
  const finishFallback = () => { if (fallback) end(); };
  const native = () => begin(true);
  const events = {
    compositionstart: native, compositionupdate: native, compositionend: end,
    beforeinput: input, input, keydown: key, blur: end, pointerdown: finishFallback, paste: finishFallback,
  };
  for (const [name, handler] of Object.entries(events)) dom.addEventListener(name, handler, true);
  return {
    get historyGroup() { return fallback ? group : null; },
    destroy() {
      clearTimeout(timer);
      for (const [name, handler] of Object.entries(events)) dom.removeEventListener(name, handler, true);
    },
  };
}
