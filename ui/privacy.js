'use strict';
(() => {
  const invoke = window.jajanInvoke || window.__TAURI__.core.invoke;
  const el = id => document.getElementById(id);
  let state = null, busy = false;
  const api = window.jajanPrivacy = {
    accepted: () => Boolean(state?.terms_accepted || state?.terms_skipped),
    onAccepted: null,
    updateBusy: () => busy || !state,
    showWelcome: () => { el('manager-navigation').hidden=true; el('privacy-welcome').hidden=false; el('notes-page').hidden=true; el('settings-page').hidden=true; },
    refresh,
  };
  function error(message) { window.jajanLanguage.bind(el('privacy-error'), 'textContent', message); el('privacy-error').hidden=!message; el('privacy-retry').hidden=!message; }
  function render() {
    const accepted=api.accepted(), ready=Boolean(state?.notice_ready);
    const termsSkipped=Boolean(state?.terms_skipped && !state.terms_accepted);
    el('privacy-welcome').hidden=accepted;
    el('manager-navigation').hidden=!accepted;
    if(!busy){
      el('privacy-terms').checked=Boolean(state?.terms_accepted);
      el('privacy-share').checked=Boolean(state?.allowed ?? state?.sharing);
      el('privacy-setting-share').checked=Boolean(state?.allowed ?? state?.sharing);
    }
    el('privacy-share').disabled=busy || !ready;
    el('privacy-share').setAttribute('aria-describedby',ready?'':'privacy-draft');
    el('privacy-setting-share').disabled=busy || !ready || termsSkipped;
    el('privacy-setting-share').setAttribute('aria-describedby',termsSkipped?'privacy-settings-terms-required':ready?'':'privacy-settings-draft');
    el('privacy-settings-terms-required').hidden=!termsSkipped;
    el('privacy-continue').disabled=busy || !state || !el('privacy-terms').checked;
    el('privacy-terms').disabled=busy || !state;
    for(const id of ['privacy-draft','privacy-settings-draft']) el(id).hidden=ready;
    window.jajanLanguage.bind(el('privacy-sharing-status'), 'textContent', busy?'저장 중':state?.sharing?'Sharing enabled':'Not sharing');
    el('privacy-storage-warning').hidden=!state?.load_failed;
    if(!accepted) api.showWelcome();
  }
  async function refresh() {
    if(busy) return state;
    const previous=state;
    try {
      const latest=await invoke('privacy_status');
      if(busy || state!==previous) return state;
      state=latest; error(''); render(); return state;
    } catch {
      if(busy || state!==previous) return state;
      state=null; render(); error('Could not load privacy choices. Sharing stays off. Retry to continue.'); throw Error('Privacy choices unavailable');
    }
  }
  async function save(onboarding) {
    if(busy || !state) return;
    if(onboarding && !el('privacy-terms').checked) return;
    if(!onboarding && (!state.terms_accepted || !state.notice_ready)) return;
    const sharing=el(onboarding?'privacy-share':'privacy-setting-share').checked;
    busy=true; render(); error('');
    try {
      state=await invoke('privacy_save',{termsAccepted:true,shareDiagnostics:sharing});
      let startupError='';
      if(onboarding) {
        try { await window.jajanAutostart?.confirmWelcome(); }
        catch(e) { startupError=String(e); }
      }
      render();
      if(onboarding) api.onAccepted?.();
      if(startupError) error(startupError);
    } catch(e) {
      if(!onboarding) state=await invoke('privacy_status').catch(()=>state);
      error(String(e));
    }
    finally { busy=false; render(); }
  }
  el('privacy-terms').addEventListener('change',()=>{el('privacy-continue').disabled=busy || !el('privacy-terms').checked;});
  el('privacy-continue').onclick=()=>save(true);
  el('privacy-setting-share').addEventListener('change',()=>save(false));
  el('privacy-exit').onclick=()=>invoke('privacy_quit').catch(()=>error('Could not exit. Please close the app.'));
  el('privacy-retry').onclick=()=>refresh().catch(()=>{});
  let openDocument = null;
  let documentRequest = 0;
  async function showDocument(kind, focus) {
    openDocument = kind;
    const ticket = ++documentRequest;
    try {
      const docs = state && state.document_locale === window.jajanLanguage.locale ? state : await invoke('privacy_status');
      if (ticket !== documentRequest) return;
      window.jajanLanguage.bind(el('privacy-document-title'), 'textContent', kind === 'terms' ? 'Terms of Use' : 'Privacy Notice');
      el('privacy-document-content').innerHTML = kind === 'terms' ? docs.terms_html : docs.notice_html;
      el('privacy-document').hidden = false;
      if (focus) el('privacy-document').focus();
    } catch (e) { if (ticket === documentRequest) error(String(e)); }
  }
  for(const id of ['privacy-read-terms','privacy-settings-terms','privacy-read-notice','privacy-settings-notice']) {
    el(id).onclick = () => showDocument(id.includes('terms') ? 'terms' : 'notice', true);
  }
  window.addEventListener('jajan-language-change', () => {
    if (openDocument) showDocument(openDocument, false);
  });
  el('privacy-document-close').onclick = () => {
    openDocument = null;
    documentRequest++;
    el('privacy-document').hidden = true;
  };
  el('privacy-document-content').addEventListener('click',e=>{if(e.target.closest('a'))e.preventDefault();});
  api.ready=refresh();
  api.ready.catch(()=>{});
})();
