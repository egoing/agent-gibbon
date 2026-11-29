'use strict';

const noticeInvoke = window.jajanInvoke || window.__TAURI__.core.invoke;
const noticeEl = id => document.getElementById(id);
let noticeStatus = null;
let noticeBusy = false;
let readyRequestedVersion = null;
let noticeFeedback = null;

const labels = {
  ready: '새 버전이 준비됐습니다',
  preparing: '설치를 위한 안전 검사를 진행 중입니다',
  installing: '업데이트를 설치하고 다시 시작합니다',
  error: '업데이트를 처리하지 못했습니다',
};

function rememberFeedback(status, errorMessage = '') {
  noticeFeedback = { phase: status.phase, version: status.version, failureStage: status.failure_stage, message: errorMessage || status.message, isError: Boolean(errorMessage) };
}

function renderNotice(status) {
  noticeStatus = status || { phase: 'error', message: '' };
  const phase = Object.hasOwn(labels, noticeStatus.phase) ? noticeStatus.phase : 'error';
  window.jajanLanguage.bind(noticeEl('notice-title'), 'textContent', labels[phase]);
  window.jajanLanguage.bind(noticeEl('notice-version'), 'textContent', noticeStatus.version ? window.jajanLanguage.msg('새 버전 {version}', {version: noticeStatus.version}) : '');
  if (noticeFeedback && (noticeFeedback.phase !== noticeStatus.phase || noticeFeedback.version !== noticeStatus.version ||
      noticeFeedback.failureStage !== noticeStatus.failure_stage)) {
    noticeFeedback = null;
  }
  const message = noticeEl('notice-message');
  window.jajanLanguage.bind(message, 'textContent', noticeFeedback?.message || noticeStatus.message || '업데이트 상태를 확인하지 못했습니다.');
  message.setAttribute('role', phase === 'error' || noticeFeedback?.isError || noticeStatus.failure_stage ? 'alert' : 'status');
  message.hidden = phase !== 'error' && !noticeFeedback && !noticeStatus.failure_stage;
  window.jajanLanguage.bind(noticeEl('notice-install'), 'textContent', phase === 'preparing' ? '작업 상태 확인 중…' : phase === 'installing' ? '설치하고 재시작 중…' : '업데이트하고 재시작');
  noticeEl('notice-install').disabled = noticeBusy || phase !== 'ready';
  noticeEl('notice-dismiss').disabled = noticeBusy && phase === 'installing';
}

async function refreshNotice() {
  try {
    const status = await noticeInvoke('updater_notice_status');
    renderNotice(status);
    if (status.phase !== 'ready') readyRequestedVersion = null;
    else if (status.version && readyRequestedVersion !== status.version) {
      await noticeInvoke('updater_notice_ready');
      readyRequestedVersion = status.version;
    }
  } catch { renderNotice({ phase: 'error', message: '업데이트 상태를 확인하지 못했습니다. 설정에서 다시 확인하세요.' }); }
}

async function installNotice() {
  if (noticeBusy || noticeStatus?.phase !== 'ready') return;
  const requestedStatus = noticeStatus;
  noticeFeedback = null;
  noticeBusy = true;
  renderNotice(noticeStatus);
  try {
    const result = await noticeInvoke('updater_notice_install');
    if (result.phase === 'ready') rememberFeedback(result);
    renderNotice(result);
  }
  catch {
    rememberFeedback(requestedStatus, '안전 검사를 마치지 못했습니다. 다시 시도하세요.');
  }
  finally { noticeBusy = false; renderNotice(noticeStatus); }
}

async function dismissNotice() {
  if (noticeBusy && noticeStatus?.phase === 'installing') return;
  const requestedStatus = noticeStatus;
  noticeEl('notice-dismiss').disabled = true;
  try { await noticeInvoke('updater_notice_dismiss'); }
  catch {
    rememberFeedback(requestedStatus || { phase: 'error' }, '안내를 닫지 못했습니다. 다시 시도하세요.');
    renderNotice(noticeStatus);
  }
}

noticeEl('notice-install').onclick = installNotice;
noticeEl('notice-dismiss').onclick = dismissNotice;
refreshNotice();
setInterval(() => { if (!document.hidden) refreshNotice(); }, 1500);
