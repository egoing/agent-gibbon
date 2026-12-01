import { sourceLanguageWindow } from './fixtures/language.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
const flush = async () => { for (let i=0; i<8; i++) await Promise.resolve(); };
function selectionUI(captureIsImage = false) {
  const events = {}, calls = [], ticks = [];
  const elements = {
    selection: {style: {}, hidden: true},
    instruction: {hidden: false},
    hint: {hidden: true},
    'drag-shade': {style: {}, hidden: false},
  };
  const context = {requestAnimationFrame: cb=>ticks.push(cb), queueMicrotask, innerWidth:1000, innerHeight:800,
    window:{captureIsImage, addEventListener:(name,fn)=>{events[name]=fn;}, __TAURI__:{ core:{ invoke:async (name,args) => {
      calls.push([name,args]);
    } } } },
    document:{getElementById:id=>elements[id],body:{setPointerCapture(){},hasPointerCapture(){return true;},releasePointerCapture(id){ calls.push(['releasePointerCapture',id]); }},addEventListener:(name,fn)=>{events[name]=fn;}},
  };
  vm.runInNewContext(readFileSync(new URL('../ui/capture.js',import.meta.url),'utf8'),sourceLanguageWindow(context));
  const ready = () => {
    events['jajan-language-change']();
    return flush();
  };
  return {events,calls,elements,ready,ticks};
}
test('reverse drag clamps to the display and submits one selection',async()=>{
  const {events,calls,ready} = selectionUI(); await ready();
  events.pointerdown({button:0,clientX:400,clientY:300,pointerId:1});
  events.pointermove({clientX:-20,clientY:100,pointerId:1});
  await events.pointerup({pointerId:1}); await events.pointerup({pointerId:1});
  const results = calls.filter(([name])=>name==='finish_capture');
  assert.equal(results.length,1);
  assert.deepEqual(JSON.parse(JSON.stringify(results[0][1])),{x:0,y:100,width:400,height:200});
});
test('click without drag creates no note; Escape cancels',async()=>{
  const {events,calls,ready} = selectionUI(); await ready();
  events.pointerdown({button:0,clientX:40,clientY:30,pointerId:1}); await events.pointerup({pointerId:1});
  events.keydown({preventDefault(){},key:'Escape'});
  assert.equal(calls.filter(([name])=>name==='finish_capture').length,0);
  assert.equal(calls.filter(([name])=>name==='cancel_capture').length,1);
});
test('selection becomes ready without requesting any screen pixels', async()=>{
  const {calls,elements,ready} = selectionUI(true);
  assert.deepEqual(calls, []);
  await ready();
  assert.deepEqual(calls.map(([name])=>name),['capture_ready']);
  assert.equal(elements.instruction.textContent,'드래그하여 캡처할 영역을 지정하세요');
  assert.equal(elements.instruction.hidden,false);
  assert.equal(elements['drag-shade'].hidden,false);
});
test('the first pointer press after paint immediately starts selection',async()=>{
  const {events,calls,ready} = selectionUI(); await ready();
  events.pointerdown({button:0,clientX:10,clientY:20,pointerId:1});
  events.pointermove({clientX:80,clientY:90,pointerId:1}); await events.pointerup({pointerId:1});
  const result=calls.find(([name])=>name==='finish_capture');
  assert.deepEqual(JSON.parse(JSON.stringify(result[1])),{x:10,y:20,width:70,height:70});
});

test('the first Escape cancels without a click even while shortcut modifiers are held',async()=>{
  const {events,calls,ready} = selectionUI(); await ready();
  events.keydown({preventDefault(){},key:'Escape',ctrlKey:true,shiftKey:true});
  events.keydown({preventDefault(){},key:'Escape',repeat:true});
  assert.equal(calls.filter(([name])=>name==='cancel_capture').length,1);
});

test('Escape releases an active drag before pointerup can commit it',async()=>{
  const {events,calls,ready} = selectionUI(); await ready();
  events.pointerdown({button:0,clientX:10,clientY:20,pointerId:7});
  events.pointermove({clientX:80,clientY:90,pointerId:7});
  events.keydown({preventDefault(){},key:'Escape'});
  await events.pointerup({pointerId:7});
  assert.deepEqual(calls.slice(-2),[['releasePointerCapture',7],['cancel_capture',undefined]]);
});

test('drag shows the selection border with no presentation event or animation frame', async () => {
  const {events, ready, ticks, elements} = selectionUI();
  await ready();
  events.pointerdown({button:0,clientX:15,clientY:20,pointerId:1});
  events.pointermove({clientX:40,clientY:60,pointerId:1});
  assert.equal(elements.selection.hidden, false);
  assert.equal(elements.instruction.hidden, true);
  assert.match(elements['drag-shade'].style.clipPath, /polygon/);
  assert.equal(elements.hint.hidden, true);
  assert.equal(ticks.length, 0);
  events.pointermove({clientX:16,clientY:21,pointerId:1});
  await events.pointerup({pointerId:1});
  assert.equal(elements.selection.hidden, true);
  assert.equal(elements.instruction.hidden, false);
  assert.equal(elements.instruction.textContent, '드래그하여 창의 위치와 크기를 지정하세요');
  assert.equal(elements['drag-shade'].style.clipPath, '');
});
