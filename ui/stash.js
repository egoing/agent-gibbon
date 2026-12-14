document.getElementById('icon')?.addEventListener('pointerdown', event => {
  if (!event.isPrimary || event.button !== 0) return;
  event.preventDefault();
  event.currentTarget.setPointerCapture(event.pointerId);
  window.jajanInvoke('stash_indicator_press', {offsetX: event.clientX, offsetY: event.clientY});
});
