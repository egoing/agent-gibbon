import { closeHistory } from '@milkdown/prose/history';
import { DOMParser as SchemaParser, Fragment, Slice } from '@milkdown/prose/model';

const formattedTags = 'h1,h2,h3,h4,h5,h6,ul,ol,blockquote,pre,code,strong,b,em,i,s,del,table,hr';

function htmlDocument(schema, html) {
  // Template contents have no browsing context. Never attach clipboard DOM.
  const template = document.createElement('template');
  template.innerHTML = html;
  const fragment = template.content;
  fragment.querySelectorAll('script,style,template,iframe,object,embed,svg,math,head,noscript').forEach(node => node.remove());
  for (const node of fragment.querySelectorAll('*')) {
    if (node.localName === 'img') {
      node.replaceWith(node.alt || '');
      continue;
    }
    const weight = node.style?.fontWeight;
    const italic = node.style?.fontStyle === 'italic';
    for (const attr of Array.from(node.attributes)) {
      if (node.localName !== 'ol' || attr.name !== 'start') node.removeAttribute(attr.name);
    }
    if (node.localName === 'span' && (italic || weight === 'bold' || Number(weight) >= 600)) {
      const mark = node.ownerDocument.createElement(italic ? 'em' : 'strong');
      mark.append(...Array.from(node.childNodes));
      if (italic && (weight === 'bold' || Number(weight) >= 600)) {
        const strong = node.ownerDocument.createElement('strong');
        strong.append(mark);
        node.replaceWith(strong);
      } else node.replaceWith(mark);
    }
  }
  if (!fragment.querySelector(formattedTags) && fragment.querySelectorAll('p').length < 2) return null;
  return SchemaParser.fromSchema(schema).parse(fragment);
}

function structuredMarkdown(text) {
  if (/^#!|^diff --git |^Traceback \(most recent call last\):/m.test(text)) return false;
  if (/^(?:`{3,}|~{3,})[^\n]*\n[\s\S]*\n(?:`{3,}|~{3,})\s*$/m.test(text)) return true;
  if (/^(?:\s*(?:const|let|var|function|def|import|return)\b|\s*(?:\[?(?:INFO|DEBUG|WARN|ERROR)\b|\d{4}-\d\d-\d\d\b))/m.test(text)) return false;
  return /^#{1,6} [^\s]/m.test(text) || /^(?:[-*+] |\d+\. )\S[^\n]*\n(?:[-*+] |\d+\. )\S/m.test(text)
    || /(?:^|\s)\*\*[^*\s][^*\n]*\*\*(?=$|[\s.,!?])/m.test(text);
}

function insertDocument(view, doc) {
  if (!doc?.content.size) return false;
  const singleParagraph = doc.childCount === 1 && doc.firstChild.type.name === 'paragraph';
  const depth = singleParagraph ? 1 : 0;
  view.dispatch(closeHistory(view.state.tr).replaceSelection(new Slice(doc.content, depth, depth))
    .setMeta('paste', true).setMeta('uiEvent', 'paste').scrollIntoView());
  return true;
}

export function insertLiteral(view, text) {
  if (!text) return;
  const { schema, selection, tr } = view.state;
  text = text.replace(/\r\n?/g, '\n');
  if (selection.$from.parent.type.spec.code || !text.includes('\n')) tr.insertText(text);
  else {
    const inline = [];
    for (const [index, line] of text.split('\n').entries()) {
      if (index) inline.push(schema.nodes.hardbreak.create());
      if (line) inline.push(schema.text(line));
    }
    tr.replaceSelection(new Slice(Fragment.fromArray(inline), 0, 0));
  }
  view.dispatch(closeHistory(tr).setMeta('paste', true).setMeta('uiEvent', 'paste').scrollIntoView());
}

export function pasteClipboard(view, data, parseMarkdown) {
  if (!data) return;
  const plain = data.getData('text/plain');
  const markdown = data.getData('text/markdown');
  if (view.state.selection.$from.parent.type.spec.code) return insertLiteral(view, plain || markdown);
  if (markdown && insertDocument(view, parseMarkdown(markdown))) return;
  const html = data.getData('text/html');
  if (html && insertDocument(view, htmlDocument(view.state.schema, html))) return;
  if (structuredMarkdown(plain) && insertDocument(view, parseMarkdown(plain))) return;
  insertLiteral(view, plain);
}
