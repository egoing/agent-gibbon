import { renderMermaidSVG } from 'beautiful-mermaid';

// Keep diagram markup outside the privileged document. SVG images cannot run
// scripts or load external resources, and the editor retains the source text.
export function mermaidView(node) {
  if (node.attrs.language !== 'mermaid') return null;
  const dom = document.createElement('details');
  dom.className = 'mermaid-block';
  const summary = document.createElement('summary');
  summary.contentEditable = 'false';
  const image = document.createElement('img');
  image.alt = 'Mermaid';
  const pre = document.createElement('pre');
  const contentDOM = document.createElement('code');
  summary.append(image);
  pre.append(contentDOM);
  dom.append(summary, pre);

  function update(next) {
    if (next.type !== node.type || next.attrs.language !== 'mermaid') return false;
    if (next !== node || !image.hasAttribute('src')) {
      try {
        const svg = renderMermaidSVG(next.textContent, { padding: 8 })
          .replace(/^\s*@import url\([^\n]+?\);/gm, '');
        // The note measures a clone before the image has finished loading.
        const root = new DOMParser().parseFromString(svg, 'image/svg+xml').documentElement;
        image.width = Math.ceil(Number(root.getAttribute('width')));
        image.height = Math.ceil(Number(root.getAttribute('height')));
        image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
        summary.hidden = false;
      } catch {
        dom.open = true;
        summary.hidden = true;
      }
    }
    node = next;
    return true;
  }
  update(node);
  return { dom, contentDOM, update,
    stopEvent: event => summary.contains(event.target),
    ignoreMutation: mutation => mutation.type !== 'selection' && !contentDOM.contains(mutation.target),
  };
}
