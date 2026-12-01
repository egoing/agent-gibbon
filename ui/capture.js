'use strict';
const invoke = window.jajanInvoke || window.__TAURI__.core.invoke;
const selection = document.getElementById('selection');
const shade = document.getElementById('drag-shade');
const instruction = document.getElementById('instruction');
const hint = document.getElementById('hint');
window.jajanLanguage.bind(instruction, 'textContent', window.captureIsImage
  ? '드래그하여 캡처할 영역을 지정하세요'
  : '드래그하여 창의 위치와 크기를 지정하세요');
for (const { x, y, width, height } of window.captureNoteFrames || []) {
  const outline = document.createElement('div');
  Object.assign(outline.style, {
    left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`
  });
  document.getElementById('note-outlines').append(outline);
}
let start, rect, ready = false, busy = false;
const point = e => ({ x: Math.max(0,Math.min(innerWidth,e.clientX)), y:Math.max(0,Math.min(innerHeight,e.clientY)) });

function showSelection(area) {
  rect = area;
  selection.hidden = !area;
  instruction.hidden = !!area;
  if (!area) {
    shade.style.clipPath = '';
    return;
  }
  const { x, y, width, height } = area;
  Object.assign(selection.style, {
    left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`
  });
  shade.style.clipPath = `polygon(evenodd, 0 0, 100% 0, 100% 100%, 0 100%, 0 0, ${x}px ${y}px, ${x}px ${y+height}px, ${x+width}px ${y+height}px, ${x+width}px ${y}px, ${x}px ${y}px)`;
}

document.addEventListener('pointerdown', e => {
  if (!ready || busy || start || e.button !== 0) return;
  start = { ...point(e), pointerId: e.pointerId };
  hint.hidden = true;
  showSelection(null);
  document.body.setPointerCapture(e.pointerId);
});
document.addEventListener('pointermove', e => {
  if (start?.pointerId !== e.pointerId) return;
  const end = point(e);
  const width = Math.abs(end.x - start.x);
  const height = Math.abs(end.y - start.y);
  showSelection(width >= 2 && height >= 2
    ? { x: Math.min(start.x, end.x), y: Math.min(start.y, end.y), width, height }
    : null);
});
document.addEventListener('lostpointercapture', e => {
  if (start?.pointerId !== e.pointerId) return;
  start = null;
  showSelection(null);
});
document.addEventListener('pointerup', async e => {
  if (start?.pointerId !== e.pointerId) return;
  start = null;
  if (!rect) return;
  busy = true;
  try { await invoke('finish_capture',rect); }
  catch(error) { hint.hidden = false; window.jajanLanguage.bind(hint, 'textContent', String(error)); busy = false; }
});
window.addEventListener('keydown', e => {
  if (e.key !== 'Escape' || busy) return;
  e.preventDefault();
  busy = true;
  const pointerId = start?.pointerId;
  start = null;
  showSelection(null);
  shade.hidden = true;
  instruction.hidden = true;
  hint.hidden = true;
  if (pointerId !== undefined && document.body.hasPointerCapture(pointerId)) {
    document.body.releasePointerCapture(pointerId);
  }
  invoke('cancel_capture').catch(error => {
    busy = false;
    shade.hidden = false;
    hint.hidden = false;
    window.jajanLanguage.bind(hint, 'textContent', String(error));
  });
}, true);
document.addEventListener('contextmenu',e => e.preventDefault());
// The native side shows the overlay after the first localized frame is ready.
window.addEventListener('jajan-language-change', () => {
  queueMicrotask(() => {
    ready = true;
    invoke('capture_ready').catch(() => {
      ready = false;
      invoke('capture_failed').catch(() => {});
    });
  });
}, { once: true });
